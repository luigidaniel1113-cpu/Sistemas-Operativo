//! Medición simple del costo de cada algoritmo de planificación.
//! No usa dependencias externas: mide con `std::time::Instant`.
//! Ejecutar con: cargo bench

use simulador_gestor_procesos::core::scheduler::Algorithm;
use simulador_gestor_procesos::simulator::Simulator;
use std::time::Instant;

const PROCESOS: u64 = 200;
const REPETICIONES: u32 = 20;

/// Simula PROCESOS procesos con ráfagas de 1 a 20 ms y llegadas escalonadas.
/// Devuelve los milisegundos simulados y la espera promedio.
fn ejecutar(algoritmo: Algorithm) -> (u64, f64) {
    let mut sim = Simulator::new(algoritmo);
    for i in 0..PROCESOS {
        let rafaga = 1 + (i * 7) % 20;
        let llegada = i * 2;
        sim.create_process_at(&format!("p{}", i), (i % 10) as u8, rafaga, 1, llegada)
            .expect("no se pudo crear el proceso");
    }
    let simulados = sim.run_until_idle(1_000_000);
    (simulados, sim.stats().avg_waiting_ms)
}

fn main() {
    let algoritmos = [
        ("FCFS", Algorithm::Fcfs),
        ("SJF", Algorithm::Sjf),
        ("SRT", Algorithm::Srt),
        ("Round Robin (q=4)", Algorithm::RoundRobin { quantum: 4 }),
        ("Prioridades", Algorithm::Priority),
    ];
    println!(
        "Benchmark: {} procesos, {} repeticiones por algoritmo\n",
        PROCESOS, REPETICIONES
    );
    println!(
        "{:<20} {:>14} {:>16} {:>14}",
        "Algoritmo", "ms simulados", "Espera prom.", "Tiempo real"
    );
    for (nombre, algoritmo) in algoritmos {
        let inicio = Instant::now();
        let mut simulados = 0;
        let mut espera = 0.0;
        for _ in 0..REPETICIONES {
            let (s, e) = ejecutar(algoritmo);
            simulados = s;
            espera = e;
        }
        let promedio = inicio.elapsed() / REPETICIONES;
        println!(
            "{:<20} {:>14} {:>13.2} ms {:>11.2?}",
            nombre, simulados, espera, promedio
        );
    }
}
