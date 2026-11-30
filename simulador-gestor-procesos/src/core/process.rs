//! Bloque de Control de Proceso (PCB), estados y causas de terminación.

use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};

/// Generador global de PID: AtomicU32 evita usar un Mutex adicional.
static NEXT_PID: AtomicU32 = AtomicU32::new(1);

/// Estados del modelo de cinco estados.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessState {
    New,
    Ready,
    Running,
    Waiting,
    /// Detenido por el usuario (equivalente a SIGSTOP); no compite por la CPU.
    Suspended,
    Terminated,
}

impl fmt::Display for ProcessState {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let text = match self {
            ProcessState::New => "Nuevo",
            ProcessState::Ready => "Listo",
            ProcessState::Running => "Ejecutando",
            ProcessState::Waiting => "Esperando",
            ProcessState::Suspended => "Suspendido",
            ProcessState::Terminated => "Terminado",
        };
        f.pad(text)
    }
}

/// Causa de terminación de un proceso.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExitReason {
    Normal,
    Error(String),
    Deadlock,
    UserKill,
}

impl fmt::Display for ExitReason {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let text = match self {
            ExitReason::Normal => "Normal".to_string(),
            ExitReason::Error(msg) => format!("Error ({})", msg),
            ExitReason::Deadlock => "Interbloqueo".to_string(),
            ExitReason::UserKill => "Terminado por el usuario".to_string(),
        };
        f.pad(&text)
    }
}

/// Recurso que un proceso tiene asignado en un momento dado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceHold {
    /// Núcleos de CPU asignados (solo mientras el proceso se ejecuta).
    Cpu(u8),
    /// Memoria asignada en MB (desde que se crea hasta que termina).
    Memory(u32),
}

impl fmt::Display for ResourceHold {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let text = match self {
            ResourceHold::Cpu(n) => format!("CPU x{}", n),
            ResourceHold::Memory(mb) => format!("RAM {} MB", mb),
        };
        f.pad(&text)
    }
}

/// Process Control Block: toda la información que el SO guarda de un proceso.
#[derive(Debug, Clone)]
pub struct Pcb {
    pub pid: u32,
    pub name: String,
    pub state: ProcessState,
    /// 0 = mayor prioridad, 9 = menor prioridad.
    pub priority: u8,
    /// Ráfaga total de CPU en ms.
    pub burst_ms: u64,
    /// Tiempo de CPU que aún le falta al proceso.
    pub remaining_ms: u64,
    /// Memoria solicitada en MB.
    pub mem_mb: u32,
    /// Instante (reloj simulado) en que el proceso llega al sistema.
    pub arrival_ms: u64,
    /// Primer instante en que obtuvo la CPU.
    pub first_run_ms: Option<u64>,
    /// Instante en que terminó.
    pub finish_ms: Option<u64>,
    pub exit_reason: Option<ExitReason>,
    /// Lista de recursos asignados (CPU y memoria) en este momento.
    pub resources: Vec<ResourceHold>,
}

impl Pcb {
    pub fn new(name: &str, priority: u8, burst_ms: u64, mem_mb: u32, arrival_ms: u64) -> Self {
        Pcb {
            pid: NEXT_PID.fetch_add(1, Ordering::SeqCst),
            name: name.to_string(),
            state: ProcessState::New,
            priority,
            burst_ms,
            remaining_ms: burst_ms,
            mem_mb,
            arrival_ms,
            first_run_ms: None,
            finish_ms: None,
            exit_reason: None,
            resources: Vec::new(),
        }
    }

    /// Cambia de estado validando que la transición sea legal.
    ///
    /// Transiciones permitidas:
    /// Nuevo→Listo, Listo→Ejecutando, Ejecutando→Listo,
    /// Ejecutando→Esperando, Esperando→Listo, Ejecutando→Terminado,
    /// Listo→Suspendido, Ejecutando→Suspendido y Suspendido→Listo.
    pub fn transition(&mut self, next: ProcessState) -> Result<(), String> {
        use ProcessState::*;
        let legal = matches!(
            (self.state, next),
            (New, Ready)
                | (Ready, Running)
                | (Running, Ready)
                | (Running, Waiting)
                | (Waiting, Ready)
                | (Running, Terminated)
                | (Ready, Suspended)
                | (Running, Suspended)
                | (Suspended, Ready)
        );
        if legal {
            self.state = next;
            Ok(())
        } else {
            Err(format!("Transición ilegal: {} -> {}", self.state, next))
        }
    }

    /// Termina el proceso (desde cualquier estado) registrando la causa.
    /// Se permite terminar desde Listo/Esperando/Nuevo para modelar `kill`.
    pub fn terminate(&mut self, reason: ExitReason) -> Result<(), String> {
        if self.state == ProcessState::Terminated {
            return Err(format!("El proceso {} ya estaba terminado", self.pid));
        }
        self.state = ProcessState::Terminated;
        self.exit_reason = Some(reason);
        Ok(())
    }

    /// Tiempo de retorno = instante de fin - instante de llegada.
    pub fn turnaround_ms(&self) -> Option<u64> {
        self.finish_ms.map(|f| f.saturating_sub(self.arrival_ms))
    }

    /// Tiempo de espera = tiempo de retorno - tiempo de CPU usado.
    pub fn waiting_ms(&self) -> Option<u64> {
        let used = self.burst_ms - self.remaining_ms;
        self.turnaround_ms().map(|t| t.saturating_sub(used))
    }

    /// Tiempo de respuesta = primer despacho - instante de llegada.
    pub fn response_ms(&self) -> Option<u64> {
        self.first_run_ms.map(|f| f.saturating_sub(self.arrival_ms))
    }

    /// Registra en el PCB la memoria que el sistema le asignó.
    pub fn grant_memory(&mut self) {
        self.resources.push(ResourceHold::Memory(self.mem_mb));
    }

    /// Registra en el PCB que el proceso tiene la CPU.
    pub fn grant_cpu(&mut self) {
        self.resources.push(ResourceHold::Cpu(1));
    }

    /// Quita la CPU de la lista de recursos (al salir de ejecución).
    pub fn revoke_cpu(&mut self) {
        self.resources.retain(|r| !matches!(r, ResourceHold::Cpu(_)));
    }

    /// Vacía la lista de recursos (al terminar el proceso).
    pub fn clear_resources(&mut self) {
        self.resources.clear();
    }

    /// Texto con los recursos asignados, por ejemplo "RAM 256 MB + CPU x1".
    pub fn resources_label(&self) -> String {
        if self.resources.is_empty() {
            return "-".to_string();
        }
        let items: Vec<String> = self.resources.iter().map(|r| r.to_string()).collect();
        items.join(" + ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transiciones_legales() {
        let mut p = Pcb::new("prueba", 1, 5, 10, 0);
        assert_eq!(p.state, ProcessState::New);
        assert!(p.transition(ProcessState::Ready).is_ok());
        assert!(p.transition(ProcessState::Running).is_ok());
        assert!(p.transition(ProcessState::Waiting).is_ok());
        assert!(p.transition(ProcessState::Ready).is_ok());
    }

    #[test]
    fn transiciones_ilegales() {
        let mut p = Pcb::new("prueba", 1, 5, 10, 0);
        assert!(p.transition(ProcessState::Running).is_err());
        assert!(p.transition(ProcessState::Terminated).is_err());
        assert_eq!(p.state, ProcessState::New);
    }

    #[test]
    fn los_pid_son_unicos() {
        let a = Pcb::new("a", 0, 1, 1, 0);
        let b = Pcb::new("b", 0, 1, 1, 0);
        assert_ne!(a.pid, b.pid);
    }

    #[test]
    fn suspension_y_reanudacion_son_transiciones_legales() {
        let mut p = Pcb::new("prueba", 1, 5, 10, 0);
        assert!(p.transition(ProcessState::Suspended).is_err());
        assert!(p.transition(ProcessState::Ready).is_ok());
        assert!(p.transition(ProcessState::Suspended).is_ok());
        assert!(p.transition(ProcessState::Running).is_err());
        assert!(p.transition(ProcessState::Ready).is_ok());
        assert!(p.transition(ProcessState::Running).is_ok());
        assert!(p.transition(ProcessState::Suspended).is_ok());
    }

    #[test]
    fn la_lista_de_recursos_se_administra() {
        let mut p = Pcb::new("prueba", 1, 5, 256, 0);
        assert_eq!(p.resources_label(), "-");
        p.grant_memory();
        p.grant_cpu();
        assert_eq!(p.resources, vec![ResourceHold::Memory(256), ResourceHold::Cpu(1)]);
        assert_eq!(p.resources_label(), "RAM 256 MB + CPU x1");
        p.revoke_cpu();
        assert_eq!(p.resources, vec![ResourceHold::Memory(256)]);
        p.clear_resources();
        assert!(p.resources.is_empty());
    }

    #[test]
    fn terminar_registra_la_causa() {
        let mut p = Pcb::new("prueba", 1, 5, 10, 0);
        assert!(p.terminate(ExitReason::UserKill).is_ok());
        assert_eq!(p.state, ProcessState::Terminated);
        assert_eq!(p.exit_reason, Some(ExitReason::UserKill));
        assert!(p.terminate(ExitReason::Normal).is_err());
    }
}
