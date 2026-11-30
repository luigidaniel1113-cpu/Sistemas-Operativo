//! Semáforo contador construido con Mutex + Condvar (sin dependencias externas).

use std::sync::{Arc, Condvar, Mutex};

/// Semáforo clonable: todos los clones comparten el mismo contador.
#[derive(Clone)]
pub struct Semaphore {
    inner: Arc<(Mutex<u32>, Condvar)>,
}

impl Semaphore {
    pub fn new(initial: u32) -> Self {
        Semaphore {
            inner: Arc::new((Mutex::new(initial), Condvar::new())),
        }
    }

    /// Operación P / wait / down: bloquea mientras el contador sea 0.
    pub fn wait(&self) {
        let (lock, cvar) = &*self.inner;
        let mut count = lock.lock().unwrap();
        while *count == 0 {
            count = cvar.wait(count).unwrap();
        }
        *count -= 1;
    }

    /// Versión no bloqueante de `wait`: devuelve false si no había permisos.
    pub fn try_wait(&self) -> bool {
        let (lock, _cvar) = &*self.inner;
        let mut count = lock.lock().unwrap();
        if *count > 0 {
            *count -= 1;
            true
        } else {
            false
        }
    }

    /// Operación V / signal / up: incrementa el contador y despierta a un hilo.
    pub fn signal(&self) {
        let (lock, cvar) = &*self.inner;
        let mut count = lock.lock().unwrap();
        *count += 1;
        cvar.notify_one();
    }

    /// Valor actual del contador (útil para pruebas y diagnóstico).
    pub fn value(&self) -> u32 {
        let (lock, _cvar) = &*self.inner;
        let count = lock.lock().unwrap();
        *count
    }
}
