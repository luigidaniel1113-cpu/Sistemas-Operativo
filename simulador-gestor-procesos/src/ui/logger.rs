//! Registro de eventos desacoplado del núcleo mediante un canal mpsc.
//! El núcleo solo envía eventos; el logger los acumula cuando se consultan.

use std::sync::mpsc::{channel, Receiver, Sender};

/// Evento del sistema: marca de tiempo simulada, proceso y descripción.
#[derive(Debug, Clone)]
pub struct Event {
    pub ts_ms: u64,
    pub pid: Option<u32>,
    pub name: String,
    pub action: String,
}

/// Convierte milisegundos simulados a HH:MM:SS.mmm
pub fn format_ts(ms: u64) -> String {
    let horas = ms / 3_600_000;
    let minutos = (ms / 60_000) % 60;
    let segundos = (ms / 1_000) % 60;
    let milis = ms % 1_000;
    format!("{:02}:{:02}:{:02}.{:03}", horas, minutos, segundos, milis)
}

pub struct Logger {
    tx: Sender<Event>,
    rx: Receiver<Event>,
    history: Vec<Event>,
}

impl Logger {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Logger {
            tx,
            rx,
            history: Vec::new(),
        }
    }

    /// Envía un evento al canal del logger.
    pub fn log(&self, ts_ms: u64, pid: Option<u32>, name: &str, action: &str) {
        let event = Event {
            ts_ms,
            pid,
            name: name.to_string(),
            action: action.to_string(),
        };
        let _ = self.tx.send(event);
    }

    /// Clona el emisor para que otro componente pueda registrar eventos.
    pub fn sender(&self) -> Sender<Event> {
        self.tx.clone()
    }

    fn drain(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            self.history.push(event);
        }
    }

    /// Historial completo de eventos (incluye los enviados hasta este momento).
    pub fn history(&mut self) -> &[Event] {
        self.drain();
        &self.history
    }

    pub fn count(&mut self) -> usize {
        self.drain();
        self.history.len()
    }
}

impl Default for Logger {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formato_de_tiempo() {
        assert_eq!(format_ts(0), "00:00:00.000");
        assert_eq!(format_ts(61_005), "00:01:01.005");
    }

    #[test]
    fn el_logger_acumula_eventos() {
        let mut logger = Logger::new();
        logger.log(5, Some(1), "bash", "Despachado");
        logger.log(9, None, "-", "Fin");
        assert_eq!(logger.count(), 2);
        assert_eq!(logger.history()[0].name, "bash");
    }
}
