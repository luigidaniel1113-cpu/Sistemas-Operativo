//! Planificador de CPU: FCFS, SJF, SRT, Round Robin y Prioridades.

use crate::core::process::{Pcb, ProcessState};
use std::collections::VecDeque;
use std::fmt;

/// Algoritmos de planificación disponibles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algorithm {
    /// Primero en llegar, primero en ser servido (no apropiativo).
    Fcfs,
    /// Trabajo más corto primero (no apropiativo).
    Sjf,
    /// Tiempo restante más corto primero (versión apropiativa de SJF).
    Srt,
    /// Turno rotatorio con un quantum en milisegundos.
    RoundRobin { quantum: u64 },
    /// Prioridades (0 = más alta), no apropiativo.
    Priority,
}

impl fmt::Display for Algorithm {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let text = match self {
            Algorithm::Fcfs => "FCFS".to_string(),
            Algorithm::Sjf => "SJF (no apropiativo)".to_string(),
            Algorithm::Srt => "SRT (apropiativo)".to_string(),
            Algorithm::RoundRobin { quantum } => format!("Round Robin (quantum={}ms)", quantum),
            Algorithm::Priority => "Prioridades (no apropiativo)".to_string(),
        };
        f.pad(&text)
    }
}

/// Cola de listos y la política con la que se elige al siguiente proceso.
pub struct Scheduler {
    pub algorithm: Algorithm,
    ready_queue: VecDeque<Pcb>,
}

impl Scheduler {
    pub fn new(algorithm: Algorithm) -> Self {
        Scheduler {
            algorithm,
            ready_queue: VecDeque::new(),
        }
    }

    pub fn set_algorithm(&mut self, algorithm: Algorithm) {
        self.algorithm = algorithm;
    }

    /// Agrega un proceso a la cola de listos (lo pasa al estado Listo).
    pub fn enqueue(&mut self, mut pcb: Pcb) {
        if pcb.state != ProcessState::Ready {
            let _ = pcb.transition(ProcessState::Ready);
        }
        self.ready_queue.push_back(pcb);
    }

    pub fn len(&self) -> usize {
        self.ready_queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ready_queue.is_empty()
    }

    pub fn queue(&self) -> &VecDeque<Pcb> {
        &self.ready_queue
    }

    /// Extrae de la cola al proceso que debe recibir la CPU según la política.
    pub fn next_process(&mut self) -> Option<Pcb> {
        let index = self.select_index()?;
        self.ready_queue.remove(index)
    }

    /// Quita un proceso de la cola de listos por su PID (para `kill`).
    pub fn remove(&mut self, pid: u32) -> Option<Pcb> {
        let index = self.ready_queue.iter().position(|p| p.pid == pid)?;
        self.ready_queue.remove(index)
    }

    /// Solo SRT es apropiativo por llegada: expropia si algún proceso listo
    /// tiene un tiempo restante estrictamente menor al del que se ejecuta.
    pub fn should_preempt(&self, running: &Pcb) -> bool {
        match self.algorithm {
            Algorithm::Srt => self
                .ready_queue
                .iter()
                .any(|p| p.remaining_ms < running.remaining_ms),
            _ => false,
        }
    }

    /// Índice del proceso elegido. `min_by_key` devuelve el primer mínimo,
    /// así que los empates se resuelven en orden FIFO.
    fn select_index(&self) -> Option<usize> {
        if self.ready_queue.is_empty() {
            return None;
        }
        match self.algorithm {
            Algorithm::Fcfs | Algorithm::RoundRobin { .. } => Some(0),
            Algorithm::Sjf | Algorithm::Srt => self
                .ready_queue
                .iter()
                .enumerate()
                .min_by_key(|(_, p)| p.remaining_ms)
                .map(|(i, _)| i),
            Algorithm::Priority => self
                .ready_queue
                .iter()
                .enumerate()
                .min_by_key(|(_, p)| p.priority)
                .map(|(i, _)| i),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pcb(nombre: &str, prioridad: u8, rafaga: u64) -> Pcb {
        Pcb::new(nombre, prioridad, rafaga, 16, 0)
    }

    #[test]
    fn fcfs_respeta_el_orden_de_llegada() {
        let mut s = Scheduler::new(Algorithm::Fcfs);
        s.enqueue(pcb("a", 0, 9));
        s.enqueue(pcb("b", 0, 1));
        assert_eq!(s.next_process().map(|p| p.name), Some("a".to_string()));
        assert_eq!(s.next_process().map(|p| p.name), Some("b".to_string()));
        assert!(s.next_process().is_none());
    }

    #[test]
    fn sjf_elige_la_rafaga_mas_corta() {
        let mut s = Scheduler::new(Algorithm::Sjf);
        s.enqueue(pcb("larga", 0, 9));
        s.enqueue(pcb("corta", 0, 2));
        s.enqueue(pcb("media", 0, 5));
        assert_eq!(s.next_process().map(|p| p.name), Some("corta".to_string()));
        assert_eq!(s.next_process().map(|p| p.name), Some("media".to_string()));
    }

    #[test]
    fn prioridades_elige_el_numero_menor() {
        let mut s = Scheduler::new(Algorithm::Priority);
        s.enqueue(pcb("baja", 7, 1));
        s.enqueue(pcb("alta", 0, 1));
        assert_eq!(s.next_process().map(|p| p.name), Some("alta".to_string()));
    }

    #[test]
    fn remove_extrae_por_pid() {
        let mut s = Scheduler::new(Algorithm::Fcfs);
        let p = pcb("x", 0, 3);
        let pid = p.pid;
        s.enqueue(p);
        assert!(s.remove(pid).is_some());
        assert!(s.is_empty());
        assert!(s.remove(pid).is_none());
    }
}
