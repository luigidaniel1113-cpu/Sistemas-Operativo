//! Pruebas de recursos: solicitud, liberación y detección de conflictos.

use simulador_gestor_procesos::core::process::ExitReason;
use simulador_gestor_procesos::core::resource::{TOTAL_CPU_CORES, TOTAL_MEMORY_MB};
use simulador_gestor_procesos::core::scheduler::Algorithm;
use simulador_gestor_procesos::simulator::Simulator;

#[test]
fn rechaza_un_proceso_que_excede_la_memoria_total() {
    let mut sim = Simulator::new(Algorithm::Fcfs);
    assert!(sim.create_process("enorme", 0, 5, 5000).is_err());
    assert_eq!(sim.resources.memory_free_mb, TOTAL_MEMORY_MB);
}

#[test]
fn detecta_conflicto_cuando_la_memoria_ya_esta_ocupada() {
    let mut sim = Simulator::new(Algorithm::Fcfs);
    assert!(sim.create_process("primero", 0, 5, 3000).is_ok());
    assert!(sim.create_process("segundo", 0, 5, 2000).is_err());
    assert_eq!(sim.resources.memory_free_mb, 1096);
}

#[test]
fn libera_los_recursos_al_terminar() {
    let mut sim = Simulator::new(Algorithm::Fcfs);
    sim.create_process("a", 0, 5, 1000).expect("crear");
    sim.create_process("b", 0, 5, 500).expect("crear");
    sim.run_until_idle(1_000);
    assert_eq!(sim.resources.memory_free_mb, TOTAL_MEMORY_MB);
    assert_eq!(sim.resources.cpu_cores_free, TOTAL_CPU_CORES);
}

#[test]
fn la_cpu_se_asigna_al_despachar() {
    let mut sim = Simulator::new(Algorithm::Fcfs);
    sim.create_process("a", 0, 10, 1000).expect("crear");
    assert_eq!(sim.resources.cpu_cores_free, TOTAL_CPU_CORES);
    sim.advance(1);
    assert_eq!(sim.resources.cpu_cores_free, 0);
    assert_eq!(sim.resources.memory_free_mb, 3096);
}

#[test]
fn terminar_un_proceso_libera_su_memoria() {
    let mut sim = Simulator::new(Algorithm::Fcfs);
    let a = sim.create_process("a", 0, 50, 1000).expect("crear");
    sim.create_process("b", 0, 50, 500).expect("crear");
    sim.advance(3);
    assert!(sim.terminate_process(a, ExitReason::UserKill).is_ok());
    assert_eq!(sim.resources.memory_free_mb, TOTAL_MEMORY_MB - 500);
    assert_eq!(sim.resources.cpu_cores_free, TOTAL_CPU_CORES);
    assert!(sim.terminate_process(a, ExitReason::UserKill).is_err());
}

#[test]
fn el_uso_de_memoria_es_consistente() {
    let mut sim = Simulator::new(Algorithm::Fcfs);
    sim.create_process("a", 0, 5, 256).expect("crear");
    sim.create_process("b", 0, 5, 512).expect("crear");
    assert_eq!(sim.resources.memory_used_mb(), 768);
}
