//! Pruebas de IPC: semáforos y canal de mensajes.

use simulador_gestor_procesos::ipc::channel::{IpcChannel, Message};
use simulador_gestor_procesos::ipc::semaphore::Semaphore;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[test]
fn el_semaforo_bloquea_hasta_recibir_signal() {
    let sem = Semaphore::new(0);
    let sem_hilo = sem.clone();
    let hilo = thread::spawn(move || {
        thread::sleep(Duration::from_millis(50));
        sem_hilo.signal();
    });
    sem.wait(); // se desbloquea cuando el otro hilo hace signal
    hilo.join().unwrap();
    assert_eq!(sem.value(), 0);
}

#[test]
fn el_semaforo_cuenta_correctamente() {
    let sem = Semaphore::new(3);
    sem.wait();
    sem.wait();
    assert_eq!(sem.value(), 1);
    sem.signal();
    assert_eq!(sem.value(), 2);
    assert!(sem.try_wait());
    assert!(sem.try_wait());
    assert!(!sem.try_wait());
}

#[test]
fn el_semaforo_binario_garantiza_exclusion_mutua() {
    let mutex_sem = Semaphore::new(1);
    let contador = Arc::new(Mutex::new(0u64));
    let mut hilos = Vec::new();

    for _ in 0..4 {
        let sem = mutex_sem.clone();
        let contador = Arc::clone(&contador);
        hilos.push(thread::spawn(move || {
            for _ in 0..500 {
                sem.wait();
                // Lectura y escritura separadas: sin el semáforo habría condición de carrera.
                let valor = *contador.lock().unwrap();
                *contador.lock().unwrap() = valor + 1;
                sem.signal();
            }
        }));
    }
    for hilo in hilos {
        hilo.join().unwrap();
    }
    assert_eq!(*contador.lock().unwrap(), 2000);
}

#[test]
fn el_canal_envia_y_recibe_mensajes() {
    let canal = IpcChannel::new();
    assert!(canal.try_recv().is_none());
    canal.send(1, 2, "hola").expect("envío");
    let mensaje = canal.recv().expect("recepción");
    assert_eq!(
        mensaje,
        Message {
            from_pid: 1,
            to_pid: 2,
            body: "hola".to_string()
        }
    );
    assert!(canal.try_recv().is_none());
}

#[test]
fn el_canal_admite_multiples_productores() {
    let canal = IpcChannel::new();
    let mut hilos = Vec::new();
    for id in 1..=3u32 {
        let tx = canal.sender();
        hilos.push(thread::spawn(move || {
            for n in 0..5 {
                tx.send(Message {
                    from_pid: id,
                    to_pid: 0,
                    body: format!("mensaje {} del productor {}", n, id),
                })
                .unwrap();
            }
        }));
    }
    for hilo in hilos {
        hilo.join().unwrap();
    }
    let mut recibidos = 0;
    while canal.recv_timeout(200).is_some() {
        recibidos += 1;
    }
    assert_eq!(recibidos, 15);
}
