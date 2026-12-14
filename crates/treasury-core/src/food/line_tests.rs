use super::*;

#[test]
fn line_key_drops_the_size() {
    assert_eq!(
        line_key(None, "Café Exemplo Torrado 500g"),
        "cafe exemplo torrado"
    );
    assert_eq!(
        line_key(None, "CAFE EXEMPLO TORRADO 250G"),
        "cafe exemplo torrado"
    );
    assert_eq!(
        line_key(Some("Marca"), "Leite Integral 1L C/12"),
        "marca leite integral"
    );
    assert_eq!(line_key(None, "Refrigerante 6x2L"), "refrigerante");
}
