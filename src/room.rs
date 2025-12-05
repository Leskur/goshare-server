use std::collections::HashMap;
use uuid::Uuid;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileInfo {
    pub id: String,
    pub name: String,
    pub size: u64,
    pub mime_type: Option<String>,
}

#[derive(Debug)]
pub struct Room {
    pub id: String,
    pub clients: Vec<String>,
    pub file_lists: HashMap<String, Vec<FileInfo>>,
}

impl Room {
    pub fn new(id: String, creator_id: String) -> Self {
        Room {
            id,
            clients: vec![creator_id],
            file_lists: HashMap::new(),
        }
    }

    pub fn add_client(&mut self, client_id: String) {
        if !self.clients.contains(&client_id) {
            self.clients.push(client_id);
        }
    }

    pub fn remove_client(&mut self, client_id: &str) -> bool {
        self.clients.retain(|id| id != client_id);
        self.file_lists.remove(client_id);
        self.clients.is_empty()
    }

    pub fn update_file_list(&mut self, client_id: &str, files: Vec<FileInfo>) {
        self.file_lists.insert(client_id.to_string(), files);
    }

    pub fn get_peers(&self, client_id: &str) -> Vec<String> {
        self.clients
            .iter()
            .filter(|id| id.as_str() != client_id)
            .cloned()
            .collect()
    }
}

pub struct RoomManager {
    rooms: HashMap<String, Room>,
    client_rooms: HashMap<String, String>,
}

impl RoomManager {
    pub fn new() -> Self {
        RoomManager {
            rooms: HashMap::new(),
            client_rooms: HashMap::new(),
        }
    }

    pub async fn create_room(&mut self, creator_id: &str) -> String {
        let room_id = Uuid::new_v4().to_string();
        let room = Room::new(room_id.clone(), creator_id.to_string());

        self.rooms.insert(room_id.clone(), room);
        self.client_rooms.insert(creator_id.to_string(), room_id.clone());

        tracing::info!("房间已创建: {}, 创建者: {}", room_id, creator_id);
        room_id
    }

    pub async fn join_room(&mut self, room_id: &str, client_id: &str) -> Result<Vec<String>, String> {
        if let Some(room) = self.rooms.get_mut(room_id) {
            let peers = room.get_peers(client_id);
            room.add_client(client_id.to_string());
            self.client_rooms.insert(client_id.to_string(), room_id.to_string());

            tracing::info!("客户端 {} 加入房间 {}", client_id, room_id);
            Ok(peers)
        } else {
            Err("房间不存在".to_string())
        }
    }

    pub async fn leave_room(&mut self, client_id: &str) -> Option<Vec<String>> {
        if let Some(room_id) = self.client_rooms.remove(client_id) {
            if let Some(room) = self.rooms.get_mut(&room_id) {
                let peers = room.get_peers(client_id);
                let is_empty = room.remove_client(client_id);

                tracing::info!("客户端 {} 离开房间 {}", client_id, room_id);

                if is_empty {
                    self.rooms.remove(&room_id);
                    tracing::info!("房间 {} 已删除（无客户端）", room_id);
                }

                return Some(peers);
            }
        }
        None
    }

    pub async fn remove_client(&mut self, client_id: &str) {
        self.leave_room(client_id).await;
    }

    pub async fn update_file_list(&mut self, client_id: &str, files: Vec<FileInfo>) -> Option<Vec<String>> {
        if let Some(room_id) = self.client_rooms.get(client_id) {
            if let Some(room) = self.rooms.get_mut(room_id) {
                room.update_file_list(client_id, files);
                let peers = room.get_peers(client_id);

                tracing::info!("客户端 {} 更新了文件列表", client_id);
                return Some(peers);
            }
        }
        None
    }
}
