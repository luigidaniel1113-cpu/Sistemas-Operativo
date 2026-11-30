//! Pruebas de operaciones sobre procesos: suspender, reanudar, terminar con
//! distintas causas y lista de recursos asignados en el PCB.

use simulador_gestor_procesos::core::process::{ExitReason, ProcessState, ResourceHold};
use simulador_gestor_procesos::core::resource::{TOTAL_CPU_CORES, TOTAL_MEMORY_MB};
use simulador_gestor_procesos::core::scheduler::Algorithm;
use simulador_gestor_procesos::simulator::Simulator;

/// Causa de terminación registrada para un PID.
fn causa(sim: &Simulator, pid: u32) -> Option<ExitReason> {
    sim.finished()
        .iter()
        .find(|p| p.pid == pid)
        .and_then(|p| p.exit_reason.clone())
}

#[test]
fn suspender_un_proceso_en_ejecucion_libera_la_cpu() {
    let mut sim = Simulator::new(Algorithm::Fcfs);
    let pid = sim.create_process("a", 0, 10, 100).expect("crear");
    sim.advance(2);
    assert_eq!(sim.running().map(|p| p.pid), Some(pid));

    assert!(sim.suspend_process(pid).is_ok());
    assert!(sim.running().is_none());
    assert_eq!(sim.resources.cpu_cores_free, TOTAL_CPU_CORES);
    assert_eq!(sim.suspended().len(), 1);
    assert_eq!(sim.suspended()[0].state, ProcessState::Suspended);
    assert_eq!(sim.suspended()[0].remaining_ms, 8);

    // Mientras está suspendido no consume CPU: el reloj avanza pero no su ráfaga.
    sim.advance(5);
    assert_eq!(sim.suspended()[0].remaining_ms, 8);

    assert!(sim.resume_process(pid).is_ok());
    sim.run_until_idle(100);
    assert_eq!(sim.finished().len(), 1);
    assert_eq!(sim.clock_ms, 2 + 5 + 8);
}

#[test]
fn un_proceso_listo_suspendido_no_se_planifica() {
    let mut sim = Simulator::new(Algorithm::Fcfs);
    sim.create_process("a", 0, 10, 100).expect("crear");
    let b = sim.create_process("b", 0, 5, 100).expect("crear");
    sim.advance(1);
    assert!(sim.suspend_process(b).is_ok());

    sim.run_until_idle(1_000);
    assert_eq!(sim.finished().len(), 1);
    assert_eq!(sim.suspended().len(), 1);

    assert!(sim.resume_process(b).is_ok());
    sim.run_until_idle(1_000);
    assert_eq!(sim.finished().len(), 2);
    assert!(sim.suspended().is_empty());
}

#[test]
fn no_se_puede_suspender_dos_veces_ni_un_pid_inexistente() {
    let mut sim = Simulator::new(Algorithm::Fcfs);
    let pid = sim.create_process("a", 0, 10, 100).expect("crear");
    assert!(sim.suspend_process(pid).is_ok());
    assert!(sim.suspend_process(pid).is_err());
    assert!(sim.suspend_process(9_999_999).is_err());
}

#[test]
fn no_se_puede_reanudar_un_proceso_que_no_esta_suspendido() {
    let mut sim = Simulator::new(Algorithm::Fcfs);
    let pid = sim.create_process("a", 0, 10, 100).expect("crear");
    assert!(sim.resume_process(pid).is_err());
    assert!(sim.resume_process(9_999_999).is_err());
}

#[test]
fn terminar_un_proceso_suspendido_libera_su_memoria() {
    let mut sim = Simulator::new(Algorithm::Fcfs);
    sim.create_process("a", 0, 10, 100).expect("crear");
    let b = sim.create_process("b", 0, 5, 500).expect("crear");
    sim.advance(1);
    assert!(sim.suspend_process(b).is_ok());
    assert!(sim.terminate_process(b, ExitReason::UserKill).is_ok());
    assert_eq!(sim.resources.memory_free_mb, TOTAL_MEMORY_MB - 100);
    assert_eq!(causa(&sim, b), Some(ExitReason::UserKill));
}

#[test]
fn las_causas_de_terminacion_se_registran() {
    let mut sim = Simulator::new(Algorithm::Fcfs);
    let a = sim.create_process("a", 0, 100, 10).expect("crear");
    let b = sim.create_process("b", 0, 100, 10).expect("crear");
    let c = sim.create_process("c", 0, 100, 10).expect("crear");
    let d = sim.create_process("d", 0, 3, 10).expect("crear");
    sim.advance(1); // "a" queda en ejecución

    assert!(sim.terminate_process(a, ExitReason::Error("falla".to_string())).is_ok());
    assert!(sim.terminate_process(b, ExitReason::Deadlock).is_ok());
    assert!(sim.terminate_process(c, ExitReason::UserKill).is_ok());
    sim.run_until_idle(100);

    assert_eq!(causa(&sim, a), Some(ExitReason::Error("falla".to_string())));
    assert_eq!(causa(&sim, b), Some(ExitReason::Deadlock));
    assert_eq!(causa(&sim, c), Some(ExitReason::UserKill));
    assert_eq!(causa(&sim, d), Some(ExitReason::Normal));
}

#[test]
fn el_pcb_lleva_la_lista_de_recursos_asignados() {
    let mut sim = Simulator::new(Algorithm::Fcfs);
    let pid = sim.create_process("a", 0, 3, 256).expect("crear");

    // Recién creado: solo tiene memoria.
    let inicial = sim
        .all_processes()
        .into_iter()
        .find(|p| p.pid == pid)
        .map(|p| p.resources.clone());
    assert_eq!(inicial, Some(vec![ResourceHold::Memory(256)]));

    // En ejecución: memoria y CPU.
    sim.advance(1);
    let ejecutando = sim.running().map(|p| p.resources.clone());
    assert_eq!(
        ejecutando,
        Some(vec![ResourceHold::Memory(256), ResourceHold::Cpu(1)])
    );

    // Al terminar: lista vacía.
    sim.run_until_idle(100);
    let final_ = sim
        .finished()
        .iter()
        .find(|p| p.pid == pid)
        .map(|p| p.resources.clone());
    assert_eq!(final_, Some(Vec::new()));
}

#[test]
fn el_log_registra_la_asignacion_y_liberacion_de_recursos() {
    let mut sim = Simulator::new(Algorithm::Fcfs);
    sim.create_process("a", 0, 2, 64).expect("crear");
    sim.run_until_idle(100);
    let acciones: Vec<String> = sim
        .logger
        .history()
        .iter()
        .map(|e| e.action.clone())
        .collect();
    assert!(acciones.iter().any(|a| a.contains("Recursos asignados: RAM 64 MB")));
    assert!(acciones.iter().any(|a| a.contains("Recursos asignados: CPU x1")));
    assert!(acciones.iter().any(|a| a.contains("Recursos liberados")));
}
