//! Comunicación entre procesos mediante paso de mensajes (canal mpsc).
//! Ejecutar con: cargo run --example mensajes_entre_procesos

use simulador_gestor_procesos::ipc::channel::{IpcChannel, Message};
use std::thread;
use std::time::Duration;

fn main() {
    let canal = IpcChannel::new();
    let tx = canal.sender();
    println!("[IPC] Proceso 1 (emisor) -> Proceso 2 (receptor) mediante un canal de mensajes\n");

    let emisor = thread::spawn(move || {
        for n in 1..=5 {
            let mensaje = Message {
                from_pid: 1,
                to_pid: 2,
                body: format!("mensaje {}", n),
            };
            println!("[Proceso 1] envía   \"{}\"", mensaje.body);
            tx.send(mensaje).expect("el canal sigue abierto");
            thread::sleep(Duration::from_millis(40));
        }
    });

    let mut recibidos = 0;
    while let Some(mensaje) = canal.recv_timeout(500) {
        println!(
            "[Proceso {}] recibe  \"{}\" (de PID {})",
            mensaje.to_pid, mensaje.body, mensaje.from_pid
        );
        recibidos += 1;
    }
    emisor.join().unwrap();
    println!("\n[IPC] {} mensajes recibidos de 5 enviados", recibidos);
}
