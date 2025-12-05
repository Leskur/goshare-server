use tokio::sync::mpsc;
use warp::ws::Message;

pub struct Client {
    pub id: String,
    pub sender: mpsc::UnboundedSender<Result<Message, warp::Error>>,
}

impl Client {
    pub fn new(id: String, sender: mpsc::UnboundedSender<Result<Message, warp::Error>>) -> Self {
        Client { id, sender }
    }
}
