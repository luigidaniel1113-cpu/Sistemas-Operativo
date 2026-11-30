//! Round Robin con quantum = 4 ms sobre los procesos del ejemplo de clase.
//! Ejecutar con: cargo run --example round_robin_demo

use simulador_gestor_procesos::core::scheduler::Algorithm;
use simulador_gestor_procesos::simulator::Simulator;
use simulador_gestor_procesos::ui::cli;

fn main() {
    let mut sim = Simulator::new(Algorithm::RoundRobin { quantum: 4 });
    for (nombre, rafaga) in [("P1", 24u64), ("P2", 3), ("P3", 3)] {
        sim.create_process(nombre, 0, rafaga, 64)
            .expect("no se pudo crear el proceso");
    }
    sim.run_until_idle(1_000);
    cli::print_gantt(&sim);
    cli::print_stats(&sim);
}
