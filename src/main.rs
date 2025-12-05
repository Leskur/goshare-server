use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{mpsc, RwLock};
use warp::ws::{Message, WebSocket};
use warp::Filter;
use futures::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

mod room;
mod client;
mod message;

use room::RoomManager;
use client::Client;
use message::{ClientMessage, ServerMessage};

type Clients = Arc<RwLock<HashMap<String, Client>>>;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let room_manager = Arc::new(RwLock::new(RoomManager::new()));
    let clients: Clients = Arc::new(RwLock::new(HashMap::new()));

    let room_manager = warp::any().map(move || room_manager.clone());
    let clients_filter = warp::any().map(move || clients.clone());

    let ws_route = warp::path("ws")
        .and(warp::ws())
        .and(room_manager)
        .and(clients_filter)
        .map(|ws: warp::ws::Ws, room_manager, clients| {
            ws.on_upgrade(move |socket| handle_connection(socket, room_manager, clients))
        });

    let routes = ws_route;

    tracing::info!("GoShare 信令服务器启动在 127.0.0.1:7788");
    warp::serve(routes).run(([127, 0, 0, 1], 7788)).await;
}

async fn handle_connection(
    ws: WebSocket,
    room_manager: Arc<RwLock<RoomManager>>,
    clients: Clients,
) {
    let (mut ws_tx, mut ws_rx) = ws.split();
    let (tx, mut rx) = mpsc::unbounded_channel();

    let client_id = Uuid::new_v4().to_string();
    let client = Client::new(client_id.clone(), tx.clone());

    clients.write().await.insert(client_id.clone(), client);

    tracing::info!("客户端已连接: {}", client_id);

    // 发送欢迎消息
    let welcome = ServerMessage::Connected { client_id: client_id.clone() };
    if let Ok(msg) = serde_json::to_string(&welcome) {
        let _ = tx.send(Ok(Message::text(msg)));
    }

    // 处理发送任务
    let send_task = tokio::spawn(async move {
        while let Some(message) = rx.recv().await {
            if let Ok(msg) = message {
                if ws_tx.send(msg).await.is_err() {
                    break;
                }
            }
        }
    });

    // 处理接收任务
    let recv_client_id = client_id.clone();
    let recv_room_manager = room_manager.clone();
    let recv_clients = clients.clone();

    while let Some(result) = ws_rx.next().await {
        match result {
            Ok(msg) => {
                if let Err(e) = handle_message(
                    &recv_client_id,
                    msg,
                    &recv_room_manager,
                    &recv_clients,
                ).await {
                    tracing::error!("处理消息错误: {:?}", e);
                }
            }
            Err(e) => {
                tracing::error!("WebSocket 错误: {:?}", e);
                break;
            }
        }
    }

    // 清理客户端
    let mut room_mgr = room_manager.write().await;
    room_mgr.remove_client(&client_id).await;
    clients.write().await.remove(&client_id);

    tracing::info!("客户端已断开: {}", client_id);
    send_task.abort();
}

async fn handle_message(
    client_id: &str,
    msg: Message,
    room_manager: &Arc<RwLock<RoomManager>>,
    clients: &Clients,
) -> Result<(), Box<dyn std::error::Error>> {
    let msg_text = msg.to_str().map_err(|_| "消息格式错误")?;
    let client_msg: ClientMessage = serde_json::from_str(msg_text)?;

    match client_msg {
        ClientMessage::CreateRoom => {
            let mut room_mgr = room_manager.write().await;
            let room_id = room_mgr.create_room(client_id).await;

            let response = ServerMessage::RoomCreated { room_id: room_id.clone() };
            send_to_client(client_id, response, clients).await;
        }

        ClientMessage::JoinRoom { room_id } => {
            let mut room_mgr = room_manager.write().await;
            match room_mgr.join_room(&room_id, client_id).await {
                Ok(peers) => {
                    let response = ServerMessage::JoinedRoom {
                        room_id: room_id.clone(),
                        peers: peers.clone(),
                    };
                    send_to_client(client_id, response, clients).await;

                    // 通知其他客户端
                    let peer_joined = ServerMessage::PeerJoined { peer_id: client_id.to_string() };
                    for peer_id in peers {
                        send_to_client(&peer_id, peer_joined.clone(), clients).await;
                    }
                }
                Err(e) => {
                    let response = ServerMessage::Error { message: e };
                    send_to_client(client_id, response, clients).await;
                }
            }
        }

        ClientMessage::LeaveRoom => {
            let mut room_mgr = room_manager.write().await;
            if let Some(peers) = room_mgr.leave_room(client_id).await {
                let peer_left = ServerMessage::PeerLeft { peer_id: client_id.to_string() };
                for peer_id in peers {
                    send_to_client(&peer_id, peer_left.clone(), clients).await;
                }
            }
        }

        ClientMessage::UpdateFileList { files } => {
            let mut room_mgr = room_manager.write().await;
            if let Some(peers) = room_mgr.update_file_list(client_id, files.clone()).await {
                let file_list_update = ServerMessage::FileListUpdate {
                    peer_id: client_id.to_string(),
                    files,
                };
                for peer_id in peers {
                    send_to_client(&peer_id, file_list_update.clone(), clients).await;
                }
            }
        }

        ClientMessage::Signal { target_peer, signal } => {
            let response = ServerMessage::Signal {
                from_peer: client_id.to_string(),
                signal,
            };
            send_to_client(&target_peer, response, clients).await;
        }
    }

    Ok(())
}

async fn send_to_client(client_id: &str, message: ServerMessage, clients: &Clients) {
    if let Some(client) = clients.read().await.get(client_id) {
        if let Ok(msg) = serde_json::to_string(&message) {
            let _ = client.sender.send(Ok(Message::text(msg)));
        }
    }
}
