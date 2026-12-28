// Il ciclo dei semafori: gli stessi numeri e la stessa regola di `sg_forme::arredo::accesa`.
import package::shaders::mondo::tempo;

const CICLO: f32 = 46.0;
const VERDE: f32 = 19.0;
const GIALLO: f32 = 3.0;
const ROSSO_GIALLO: f32 = 1.2;

/// Luce 0 rosso, 1 giallo, 2 verde, 3 pedoni fermi, 4 pedoni avanti.
fn accesa(luce: i32, fase: f32) -> bool {
    let t = fract(tempo() / CICLO + fase) * CICLO;
    let rosso = t >= VERDE + GIALLO;
    let avanti = t > VERDE + GIALLO + 2.0 && t < CICLO - 6.0;
    if luce == 0 { return rosso; }
    if luce == 1 { return (t >= VERDE && !rosso) || t > CICLO - ROSSO_GIALLO; }
    if luce == 2 { return t < VERDE; }
    if luce == 3 { return !avanti; }
    return avanti;
}
