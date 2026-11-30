//! Motor de simulación: reloj de 1 ms, despacho, expropiación y recursos.
//!
//! Orden de eventos dentro de un tick:
//! 1. Se admiten los procesos que llegan en el instante actual.
//! 2. (SRT) Se expropia si hay un proceso listo con menos tiempo restante.
//! 3. Si la CPU está libre, el planificador despacha un proceso.
//! 4. El proceso ejecuta 1 ms y avanza el reloj.
//! 5. Se admiten las llegadas del nuevo instante (antes de reencolar al
//!    proceso expropiado) y se resuelve fin de ráfaga o fin de quantum.

use crate::core::process::{ExitReason, Pcb, ProcessState};
use crate::core::resource::ResourcePool;
use crate::core::scheduler::{Algorithm, Scheduler};
use crate::ui::logger::Logger;

/// Tramo continuo de ejecución de un proceso (para el diagrama de Gantt).
#[derive(Debug, Clone)]
pub struct GanttSlice {
    pub pid: u32,
    pub name: String,
    pub start_ms: u64,
    pub end_ms: u64,
}

/// Métricas promedio de los procesos que terminaron normalmente.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stats {
    pub finished: usize,
    pub avg_waiting_ms: f64,
    pub avg_turnaround_ms: f64,
    pub avg_response_ms: f64,
}

pub struct Simulator {
    pub clock_ms: u64,
    pub scheduler: Scheduler,
    pub resources: ResourcePool,
    pub logger: Logger,
    running: Option<Pcb>,
    quantum_used: u64,
    pending: Vec<Pcb>,
    blocked: Vec<Pcb>,
    suspended: Vec<Pcb>,
    finished: Vec<Pcb>,
    gantt: Vec<GanttSlice>,
}

impl Simulator {
    pub fn new(algorithm: Algorithm) -> Self {
        let sim = Simulator {
            clock_ms: 0,
            scheduler: Scheduler::new(algorithm),
            resources: ResourcePool::new(),
            logger: Logger::new(),
            running: None,
            quantum_used: 0,
            pending: Vec::new(),
            blocked: Vec::new(),
            suspended: Vec::new(),
            finished: Vec::new(),
            gantt: Vec::new(),
        };
        sim.logger
            .log(0, None, "-", &format!("Simulador iniciado ({})", algorithm));
        sim
    }

    // ------------------------------------------------------------------
    // Creación y terminación de procesos
    // ------------------------------------------------------------------

    /// Crea un proceso que llega en el instante actual del reloj.
    pub fn create_process(
        &mut self,
        name: &str,
        priority: u8,
        burst_ms: u64,
        mem_mb: u32,
    ) -> Result<u32, String> {
        let now = self.clock_ms;
        self.create_process_at(name, priority, burst_ms, mem_mb, now)
    }

    /// Crea un proceso que llegará en `arrival_ms` (nunca en el pasado).
    /// La memoria se reserva al crearlo; si no alcanza, la creación se rechaza.
    pub fn create_process_at(
        &mut self,
        name: &str,
        priority: u8,
        burst_ms: u64,
        mem_mb: u32,
        arrival_ms: u64,
    ) -> Result<u32, String> {
        if name.trim().is_empty() {
            return Err("El nombre del proceso no puede estar vacío".to_string());
        }
        if burst_ms == 0 {
            return Err("La ráfaga de CPU debe ser mayor que 0 ms".to_string());
        }
        if priority > 9 {
            return Err("La prioridad debe estar entre 0 y 9".to_string());
        }
        if let Err(reason) = self.resources.request(0, mem_mb) {
            self.logger.log(
                self.clock_ms,
                None,
                name,
                &format!("Creación rechazada: {}", reason),
            );
            return Err(reason);
        }

        let arrival = arrival_ms.max(self.clock_ms);
        let mut pcb = Pcb::new(name.trim(), priority, burst_ms, mem_mb, arrival);
        pcb.grant_memory();
        let pid = pcb.pid;
        self.logger
            .log(self.clock_ms, Some(pid), &pcb.name, "Creado → Nuevo");
        self.logger.log(
            self.clock_ms,
            Some(pid),
            &pcb.name,
            &format!("Recursos asignados: RAM {} MB", mem_mb),
        );

        if arrival <= self.clock_ms {
            self.admit(pcb);
        } else {
            self.pending.push(pcb);
        }
        Ok(pid)
    }

    /// Termina un proceso en cualquier estado (equivalente a `kill`).
    pub fn terminate_process(&mut self, pid: u32, reason: ExitReason) -> Result<(), String> {
        if self.running.as_ref().map(|p| p.pid) == Some(pid) {
            if let Some(pcb) = self.running.take() {
                self.finish(pcb, reason, true);
            }
            return Ok(());
        }
        if let Some(pcb) = self.scheduler.remove(pid) {
            self.finish(pcb, reason, false);
            return Ok(());
        }
        let blocked_index = self.blocked.iter().position(|p| p.pid == pid);
        if let Some(index) = blocked_index {
            let pcb = self.blocked.remove(index);
            self.finish(pcb, reason, false);
            return Ok(());
        }
        let suspended_index = self.suspended.iter().position(|p| p.pid == pid);
        if let Some(index) = suspended_index {
            let pcb = self.suspended.remove(index);
            self.finish(pcb, reason, false);
            return Ok(());
        }
        let pending_index = self.pending.iter().position(|p| p.pid == pid);
        if let Some(index) = pending_index {
            let pcb = self.pending.remove(index);
            self.finish(pcb, reason, false);
            return Ok(());
        }
        Err(format!("No existe un proceso activo con PID {}", pid))
    }

    // ------------------------------------------------------------------
    // Bloqueo por E/S
    // ------------------------------------------------------------------

    /// El proceso en ejecución solicita E/S: pasa a Esperando y libera la CPU.
    pub fn block_running(&mut self) -> Result<u32, String> {
        let mut pcb = match self.running.take() {
            Some(p) => p,
            None => return Err("No hay ningún proceso en ejecución".to_string()),
        };
        let _ = pcb.transition(ProcessState::Waiting);
        pcb.revoke_cpu();
        self.resources.release(1, 0);
        self.quantum_used = 0;
        let pid = pcb.pid;
        self.logger.log(
            self.clock_ms,
            Some(pid),
            &pcb.name,
            "Solicitó E/S → Esperando (CPU liberada)",
        );
        self.blocked.push(pcb);
        Ok(pid)
    }

    /// Termina la E/S de un proceso: Esperando → Listo.
    pub fn wake(&mut self, pid: u32) -> Result<(), String> {
        let index = self.blocked.iter().position(|p| p.pid == pid);
        match index {
            Some(i) => {
                let pcb = self.blocked.remove(i);
                self.logger
                    .log(self.clock_ms, Some(pid), &pcb.name, "Fin de E/S → Listo");
                self.scheduler.enqueue(pcb);
                Ok(())
            }
            None => Err(format!("El PID {} no está en estado Esperando", pid)),
        }
    }

    // ------------------------------------------------------------------
    // Suspensión y reanudación (equivalentes a SIGSTOP / SIGCONT)
    // ------------------------------------------------------------------

    /// Suspende un proceso Listo o en Ejecución. Si estaba en la CPU, la libera.
    pub fn suspend_process(&mut self, pid: u32) -> Result<(), String> {
        if self.running.as_ref().map(|p| p.pid) == Some(pid) {
            if let Some(mut pcb) = self.running.take() {
                let _ = pcb.transition(ProcessState::Suspended);
                pcb.revoke_cpu();
                self.resources.release(1, 0);
                self.quantum_used = 0;
                self.logger.log(
                    self.clock_ms,
                    Some(pid),
                    &pcb.name,
                    "Suspendido por el usuario: Ejecutando → Suspendido (CPU liberada)",
                );
                self.suspended.push(pcb);
            }
            return Ok(());
        }
        if let Some(mut pcb) = self.scheduler.remove(pid) {
            let _ = pcb.transition(ProcessState::Suspended);
            self.logger.log(
                self.clock_ms,
                Some(pid),
                &pcb.name,
                "Suspendido por el usuario: Listo → Suspendido",
            );
            self.suspended.push(pcb);
            return Ok(());
        }
        if self.suspended.iter().any(|p| p.pid == pid) {
            return Err(format!("El PID {} ya está suspendido", pid));
        }
        Err(format!(
            "Solo se pueden suspender procesos Listos o en Ejecución (PID {})",
            pid
        ))
    }

    /// Reanuda un proceso suspendido: vuelve al final de la cola de listos.
    pub fn resume_process(&mut self, pid: u32) -> Result<(), String> {
        let index = self.suspended.iter().position(|p| p.pid == pid);
        match index {
            Some(i) => {
                let pcb = self.suspended.remove(i);
                self.logger.log(
                    self.clock_ms,
                    Some(pid),
                    &pcb.name,
                    "Reanudado por el usuario: Suspendido → Listo",
                );
                self.scheduler.enqueue(pcb);
                Ok(())
            }
            None => Err(format!("El PID {} no está suspendido", pid)),
        }
    }

    pub fn set_algorithm(&mut self, algorithm: Algorithm) {
        self.scheduler.set_algorithm(algorithm);
        self.logger.log(
            self.clock_ms,
            None,
            "-",
            &format!("Algoritmo cambiado a {}", algorithm),
        );
    }

    // ------------------------------------------------------------------
    // Avance del reloj
    // ------------------------------------------------------------------

    /// Avanza la simulación exactamente 1 ms.
    pub fn tick(&mut self) {
        self.admit_arrivals();

        let must_preempt = match &self.running {
            Some(run) => self.scheduler.should_preempt(run),
            None => false,
        };
        if must_preempt {
            self.preempt("Expropiado por un proceso con menor tiempo restante");
        }

        self.dispatch();

        let mut run = match self.running.take() {
            Some(p) => p,
            None => {
                // CPU ociosa: nadie listo, el tiempo simplemente avanza.
                self.clock_ms += 1;
                return;
            }
        };

        let start = self.clock_ms;
        run.remaining_ms = run.remaining_ms.saturating_sub(1);
        self.quantum_used += 1;
        self.clock_ms += 1;
        let end = self.clock_ms;
        self.record_gantt(run.pid, &run.name, start, end);
        self.admit_arrivals();

        if run.remaining_ms == 0 {
            self.finish(run, ExitReason::Normal, true);
        } else if self.quantum_expired() {
            self.preempt_pcb(run, "Quantum expirado");
        } else {
            self.running = Some(run);
        }
    }

    /// Avanza `ms` milisegundos.
    pub fn advance(&mut self, ms: u64) {
        for _ in 0..ms {
            self.tick();
        }
    }

    /// ¿Queda trabajo por hacer? (los procesos Esperando no cuentan: dependen de `wake`).
    pub fn has_work(&self) -> bool {
        self.running.is_some() || !self.scheduler.is_empty() || !self.pending.is_empty()
    }

    /// Ejecuta hasta que no quede trabajo o se alcance `max_ms`. Devuelve los ms avanzados.
    pub fn run_until_idle(&mut self, max_ms: u64) -> u64 {
        let mut elapsed = 0;
        while self.has_work() && elapsed < max_ms {
            self.tick();
            elapsed += 1;
        }
        elapsed
    }

    // ------------------------------------------------------------------
    // Consultas
    // ------------------------------------------------------------------

    pub fn running(&self) -> Option<&Pcb> {
        self.running.as_ref()
    }

    pub fn blocked(&self) -> &[Pcb] {
        &self.blocked
    }

    pub fn suspended(&self) -> &[Pcb] {
        &self.suspended
    }

    pub fn finished(&self) -> &[Pcb] {
        &self.finished
    }

    pub fn gantt(&self) -> &[GanttSlice] {
        &self.gantt
    }

    /// Todos los procesos conocidos, ordenados por PID.
    pub fn all_processes(&self) -> Vec<&Pcb> {
        let mut all: Vec<&Pcb> = Vec::new();
        if let Some(run) = &self.running {
            all.push(run);
        }
        all.extend(self.scheduler.queue().iter());
        all.extend(self.blocked.iter());
        all.extend(self.suspended.iter());
        all.extend(self.pending.iter());
        all.extend(self.finished.iter());
        all.sort_by_key(|p| p.pid);
        all
    }

    /// Métricas promedio de los procesos que terminaron con causa Normal.
    pub fn stats(&self) -> Stats {
        let done: Vec<&Pcb> = self
            .finished
            .iter()
            .filter(|p| p.exit_reason == Some(ExitReason::Normal))
            .collect();
        if done.is_empty() {
            return Stats {
                finished: 0,
                avg_waiting_ms: 0.0,
                avg_turnaround_ms: 0.0,
                avg_response_ms: 0.0,
            };
        }
        let n = done.len() as f64;
        let waiting: u64 = done.iter().map(|p| p.waiting_ms().unwrap_or(0)).sum();
        let turnaround: u64 = done.iter().map(|p| p.turnaround_ms().unwrap_or(0)).sum();
        let response: u64 = done.iter().map(|p| p.response_ms().unwrap_or(0)).sum();
        Stats {
            finished: done.len(),
            avg_waiting_ms: waiting as f64 / n,
            avg_turnaround_ms: turnaround as f64 / n,
            avg_response_ms: response as f64 / n,
        }
    }

    // ------------------------------------------------------------------
    // Funciones internas
    // ------------------------------------------------------------------

    fn admit(&mut self, pcb: Pcb) {
        self.logger
            .log(self.clock_ms, Some(pcb.pid), &pcb.name, "Admitido → Listo");
        self.scheduler.enqueue(pcb);
    }

    fn admit_arrivals(&mut self) {
        let mut i = 0;
        while i < self.pending.len() {
            if self.pending[i].arrival_ms <= self.clock_ms {
                let pcb = self.pending.remove(i);
                self.admit(pcb);
            } else {
                i += 1;
            }
        }
    }

    /// Asigna la CPU al siguiente proceso elegido por el planificador.
    fn dispatch(&mut self) {
        if self.running.is_some() || self.resources.cpu_cores_free < 1 {
            return;
        }
        if let Some(mut pcb) = self.scheduler.next_process() {
            if self.resources.request(1, 0).is_err() {
                self.scheduler.enqueue(pcb);
                return;
            }
            let _ = pcb.transition(ProcessState::Running);
            pcb.grant_cpu();
            if pcb.first_run_ms.is_none() {
                pcb.first_run_ms = Some(self.clock_ms);
            }
            self.quantum_used = 0;
            let action = format!(
                "Despachado → Ejecutando ({}) | Recursos asignados: CPU x1",
                self.scheduler.algorithm
            );
            self.logger
                .log(self.clock_ms, Some(pcb.pid), &pcb.name, &action);
            self.running = Some(pcb);
        }
    }

    fn preempt(&mut self, reason: &str) {
        if let Some(pcb) = self.running.take() {
            self.preempt_pcb(pcb, reason);
        }
    }

    /// Saca un proceso de la CPU y lo devuelve a la cola de listos.
    fn preempt_pcb(&mut self, mut pcb: Pcb, reason: &str) {
        pcb.revoke_cpu();
        self.resources.release(1, 0);
        self.quantum_used = 0;
        self.logger.log(
            self.clock_ms,
            Some(pcb.pid),
            &pcb.name,
            &format!("{} → Listo (CPU liberada)", reason),
        );
        self.scheduler.enqueue(pcb);
    }

    fn quantum_expired(&self) -> bool {
        match self.scheduler.algorithm {
            Algorithm::RoundRobin { quantum } => self.quantum_used >= quantum,
            _ => false,
        }
    }

    /// Termina un proceso, libera sus recursos y lo archiva.
    fn finish(&mut self, mut pcb: Pcb, reason: ExitReason, holds_cpu: bool) {
        pcb.finish_ms = Some(self.clock_ms);
        let used = pcb.burst_ms - pcb.remaining_ms;
        let _ = pcb.terminate(reason.clone());
        let cpu = if holds_cpu { 1 } else { 0 };
        self.resources.release(cpu, pcb.mem_mb);
        pcb.clear_resources();
        if holds_cpu {
            self.quantum_used = 0;
        }
        let freed = if holds_cpu {
            format!("CPU x1 + RAM {} MB", pcb.mem_mb)
        } else {
            format!("RAM {} MB", pcb.mem_mb)
        };
        self.logger.log(
            self.clock_ms,
            Some(pcb.pid),
            &pcb.name,
            &format!("Terminado → {} ({} ms de CPU usados)", reason, used),
        );
        self.logger.log(
            self.clock_ms,
            Some(pcb.pid),
            &pcb.name,
            &format!("Recursos liberados: {}", freed),
        );
        self.finished.push(pcb);
    }

    fn record_gantt(&mut self, pid: u32, name: &str, start_ms: u64, end_ms: u64) {
        if let Some(last) = self.gantt.last_mut() {
            if last.pid == pid && last.end_ms == start_ms {
                last.end_ms = end_ms;
                return;
            }
        }
        self.gantt.push(GanttSlice {
            pid,
            name: name.to_string(),
            start_ms,
            end_ms,
        });
    }
}
