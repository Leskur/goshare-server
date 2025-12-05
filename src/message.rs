use serde::{Deserialize, Serialize};
use serde_json::Value;
use crate::room::FileInfo;

#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
pub enum ClientMessage {
    #[serde(rename = "create_room")]
    CreateRoom,

    #[serde(rename = "join_room")]
    JoinRoom { room_id: String },

    #[serde(rename = "leave_room")]
    LeaveRoom,

    #[serde(rename = "update_file_list")]
    UpdateFileList { files: Vec<FileInfo> },

    #[serde(rename = "signal")]
    Signal {
        target_peer: String,
        signal: Value,
    },
}

#[derive(Debug, Serialize, Clone)]
#[serde(tag = "type")]
pub enum ServerMessage {
    #[serde(rename = "connected")]
    Connected { client_id: String },

    #[serde(rename = "room_created")]
    RoomCreated { room_id: String },

    #[serde(rename = "joined_room")]
    JoinedRoom {
        room_id: String,
        peers: Vec<String>,
    },

    #[serde(rename = "peer_joined")]
    PeerJoined { peer_id: String },

    #[serde(rename = "peer_left")]
    PeerLeft { peer_id: String },

    #[serde(rename = "file_list_update")]
    FileListUpdate {
        peer_id: String,
        files: Vec<FileInfo>,
    },

    #[serde(rename = "signal")]
    Signal {
        from_peer: String,
        signal: Value,
    },

    #[serde(rename = "error")]
    Error { message: String },
}
