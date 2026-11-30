# Diagrama de estados de un proceso

![Diagrama de estados](diagrama_estados.png)

Versión en texto:

```
            admisión                despacho
  Nuevo ───────────────► Listo ◄───────────────────────────┐
                           │  ▲ ▲                           │
                  despacho │  │ │ reanudar                  │ fin de E/S
                           ▼  │ │ (SIGCONT)                 │
   fin de quantum     Ejecutando ─────────────────────► Esperando
   o expropiación ◄───────┘  │    solicitud de E/S
                             │
          suspender          │ fin de ráfaga
          (SIGSTOP)          ▼
   Listo ──► Suspendido   Terminado
   Ejecutando ──► Suspendido
```

| Transición | Causa |
|---|---|
| Nuevo → Listo | El sistema admite el proceso y lo coloca en la cola de listos |
| Listo → Ejecutando | El planificador le asigna la CPU (despacho) |
| Ejecutando → Listo | Expira el quantum (Round Robin) o llega un proceso con menos tiempo restante (SRT) |
| Ejecutando → Esperando | El proceso solicita una operación de E/S |
| Esperando → Listo | Termina la operación de E/S |
| Listo → Suspendido | El usuario suspende al proceso (no competirá por la CPU) |
| Ejecutando → Suspendido | El usuario suspende al proceso en ejecución; la CPU queda libre |
| Suspendido → Listo | El usuario reanuda al proceso; vuelve al final de la cola de listos |
| Ejecutando → Terminado | El proceso termina su ráfaga de CPU |

Además, `terminate_process` (opción *kill* del menú) permite terminar un proceso desde cualquier estado. La causa de terminación queda registrada en el PCB: `Normal`, `UserKill` (usuario), `Error` o `Deadlock` (interbloqueo).
