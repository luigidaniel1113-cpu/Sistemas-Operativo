//! Pruebas de integración de los algoritmos de planificación.
//! Los casos reproducen los ejemplos vistos en clase (FCFS, SJF, SRT y RR).

use simulador_gestor_procesos::core::process::{ExitReason, ProcessState};
use simulador_gestor_procesos::core::scheduler::Algorithm;
use simulador_gestor_procesos::simulator::Simulator;

/// Crea los procesos (nombre, prioridad, ráfaga, llegada), ejecuta hasta terminar y devuelve el simulador.
fn ejecutar(algoritmo: Algorithm, procesos: &[(&str, u8, u64, u64)]) -> Simulator {
    let mut sim = Simulator::new(algoritmo);
    for (nombre, prioridad, rafaga, llegada) in procesos {
        sim.create_process_at(nombre, *prioridad, *rafaga, 16, *llegada)
            .expect("no se pudo crear el proceso");
    }
    sim.run_until_idle(10_000);
    sim
}

/// Tramos del diagrama de Gantt como (nombre, inicio, fin). No se usan PID porque son globales.
fn tramos(sim: &Simulator) -> Vec<(String, u64, u64)> {
    sim.gantt()
        .iter()
        .map(|s| (s.name.clone(), s.start_ms, s.end_ms))
        .collect()
}

fn t(nombre: &str, inicio: u64, fin: u64) -> (String, u64, u64) {
    (nombre.to_string(), inicio, fin)
}

fn casi_igual(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn fcfs_ejemplo_clasico() {
    let sim = ejecutar(
        Algorithm::Fcfs,
        &[("P1", 0, 24, 0), ("P2", 0, 3, 0), ("P3", 0, 3, 0)],
    );
    assert_eq!(
        tramos(&sim),
        vec![t("P1", 0, 24), t("P2", 24, 27), t("P3", 27, 30)]
    );
    let stats = sim.stats();
    assert_eq!(stats.finished, 3);
    assert!(casi_igual(stats.avg_waiting_ms, 17.0));
}

#[test]
fn sjf_ejemplo_de_clase() {
    let sim = ejecutar(
        Algorithm::Sjf,
        &[("P1", 0, 6, 0), ("P2", 0, 8, 0), ("P3", 0, 7, 0), ("P4", 0, 3, 0)],
    );
    assert_eq!(
        tramos(&sim),
        vec![t("P4", 0, 3), t("P1", 3, 9), t("P3", 9, 16), t("P2", 16, 24)]
    );
    assert!(casi_igual(sim.stats().avg_waiting_ms, 7.0));
}

#[test]
fn round_robin_quantum_4() {
    let sim = ejecutar(
        Algorithm::RoundRobin { quantum: 4 },
        &[("P1", 0, 24, 0), ("P2", 0, 3, 0), ("P3", 0, 3, 0)],
    );
    assert_eq!(
        tramos(&sim),
        vec![t("P1", 0, 4), t("P2", 4, 7), t("P3", 7, 10), t("P1", 10, 30)]
    );
    assert!(casi_igual(sim.stats().avg_waiting_ms, 17.0 / 3.0));
}

#[test]
fn srt_apropiativo_con_llegadas_distintas() {
    let sim = ejecutar(
        Algorithm::Srt,
        &[("P1", 0, 8, 0), ("P2", 0, 4, 1), ("P3", 0, 9, 2), ("P4", 0, 5, 3)],
    );
    assert_eq!(
        tramos(&sim),
        vec![
            t("P1", 0, 1),
            t("P2", 1, 5),
            t("P4", 5, 10),
            t("P1", 10, 17),
            t("P3", 17, 26)
        ]
    );
    assert!(casi_igual(sim.stats().avg_waiting_ms, 6.5));
}

#[test]
fn prioridades_atiende_primero_el_numero_menor() {
    let sim = ejecutar(
        Algorithm::Priority,
        &[("baja", 5, 4, 0), ("alta", 0, 4, 0), ("media", 2, 4, 0)],
    );
    assert_eq!(
        tramos(&sim),
        vec![t("alta", 0, 4), t("media", 4, 8), t("baja", 8, 12)]
    );
}

#[test]
fn la_cpu_queda_ociosa_hasta_que_llega_el_proceso() {
    let sim = ejecutar(Algorithm::Fcfs, &[("tardio", 0, 3, 5)]);
    assert_eq!(tramos(&sim), vec![t("tardio", 5, 8)]);
    assert_eq!(sim.clock_ms, 8);
    assert!(casi_igual(sim.stats().avg_waiting_ms, 0.0));
}

#[test]
fn todos_los_procesos_terminan_normalmente() {
    let sim = ejecutar(
        Algorithm::RoundRobin { quantum: 3 },
        &[("A", 1, 7, 0), ("B", 1, 5, 0), ("C", 1, 9, 2)],
    );
    assert_eq!(sim.finished().len(), 3);
    for p in sim.finished() {
        assert_eq!(p.state, ProcessState::Terminated);
        assert_eq!(p.exit_reason, Some(ExitReason::Normal));
        assert_eq!(p.remaining_ms, 0);
    }
}

#[test]
fn bloquear_y_despertar_un_proceso() {
    let mut sim = Simulator::new(Algorithm::Fcfs);
    let pid = sim.create_process("io", 0, 10, 16).expect("crear");
    sim.advance(2);
    assert_eq!(sim.block_running(), Ok(pid));
    assert!(sim.running().is_none());
    assert_eq!(sim.blocked().len(), 1);
    assert!(sim.wake(pid).is_ok());
    sim.run_until_idle(100);
    assert_eq!(sim.finished().len(), 1);
    assert!(sim.wake(pid).is_err());
}

#[test]
fn comparacion_de_algoritmos_con_la_misma_carga() {
    // Es la misma carga que usa `cargo run -- --demo-algoritmos`.
    let carga: [(&str, u8, u64, u64); 4] = [
        ("bash", 2, 8, 0),
        ("gcc", 1, 4, 1),
        ("chrome", 3, 9, 2),
        ("editor", 0, 5, 3),
    ];
    let esperados = [
        (Algorithm::Fcfs, 8.75),
        (Algorithm::Sjf, 7.75),
        (Algorithm::Srt, 6.5),
        (Algorithm::RoundRobin { quantum: 4 }, 11.75),
        (Algorithm::Priority, 8.0),
    ];
    for (algoritmo, espera) in esperados {
        let sim = ejecutar(algoritmo, &carga);
        let obtenida = sim.stats().avg_waiting_ms;
        assert!(
            casi_igual(obtenida, espera),
            "{:?}: se esperaba {} y se obtuvo {}",
            algoritmo,
            espera,
            obtenida
        );
    }
}
