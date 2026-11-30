//! Canal de mensajes entre procesos (IPC) sobre `std::sync::mpsc`.

use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::time::Duration;

/// Mensaje que viaja de un proceso a otro.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub from_pid: u32,
    pub to_pid: u32,
    pub body: String,
}

/// Canal multi-productor / un solo consumidor.
pub struct IpcChannel {
    tx: Sender<Message>,
    rx: Receiver<Message>,
}

impl IpcChannel {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        IpcChannel { tx, rx }
    }

    /// Clona el extremo emisor para entregarlo a otro hilo/proceso.
    pub fn sender(&self) -> Sender<Message> {
        self.tx.clone()
    }

    pub fn send(&self, from_pid: u32, to_pid: u32, body: &str) -> Result<(), String> {
        self.tx
            .send(Message {
                from_pid,
                to_pid,
                body: body.to_string(),
            })
            .map_err(|e| format!("No se pudo enviar el mensaje: {}", e))
    }

    /// Recepción bloqueante: espera hasta que llegue un mensaje.
    pub fn recv(&self) -> Result<Message, String> {
        self.rx.recv().map_err(|e| format!("Canal cerrado: {}", e))
    }

    /// Recepción con tiempo límite en milisegundos.
    pub fn recv_timeout(&self, ms: u64) -> Option<Message> {
        self.rx.recv_timeout(Duration::from_millis(ms)).ok()
    }

    /// Recepción no bloqueante.
    pub fn try_recv(&self) -> Option<Message> {
        match self.rx.try_recv() {
            Ok(msg) => Some(msg),
            Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => None,
        }
    }
}

impl Default for IpcChannel {
    fn default() -> Self {
        Self::new()
    }
}
