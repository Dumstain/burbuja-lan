//! Los identificadores que se turnan entre lo que sale y se va.
use super::*;

#[test]
fn se_turnan_entre_pocos_y_nunca_toca_el_que_se_acaba_de_ir() {
    let ctx = Context::default();
    let mut cuenta = 0;
    let (mut vivos, mut todos): (Vec<Id>, Vec<Id>) = (vec![], vec![]);
    let mut se_fue = None;
    for n in 0..400 {
        let id = turno(&ctx, "x", &mut cuenta, |id| vivos.contains(&id));
        assert!(!vivos.contains(&id));
        assert_ne!(Some(id), se_fue, "{n}");
        vivos.push(id);
        if !todos.contains(&id) {
            todos.push(id);
        }
        // Al principio hay uno a la vez; después, hasta dos.
        if vivos.len() > n / 200 {
            se_fue = Some(vivos.remove(0));
        }
    }
    assert_eq!(todos.len(), 4);
    // Si hay más a la vez de los que se turnan, a cada uno le toca el suyo.
    for _ in 0..12 {
        let id = turno(&ctx, "x", &mut cuenta, |id| vivos.contains(&id));
        assert!(!vivos.contains(&id));
        vivos.push(id);
    }
}
