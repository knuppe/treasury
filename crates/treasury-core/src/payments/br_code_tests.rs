use super::*;

#[test]
fn br_code_has_the_fields_and_a_valid_crc() {
    let p = payload(
        "123e4567-e89b-12d3-a456-426614174000",
        "Loja Exemplo Ltda",
        "Florianópolis",
    )
    .unwrap();
    assert!(p.starts_with("000201"));
    assert!(p.contains("0014br.gov.bcb.pix0136123e4567-e89b-12d3-a456-426614174000"));
    assert!(p.contains("5917LOJA EXEMPLO LTDA"));
    assert!(p.contains("6013FLORIANOPOLIS"));
    assert!(p.contains("62070503***"));
    // The CRC matches the one computed over everything up to "6304".
    let (body, crc) = p.split_at(p.len() - 4);
    assert_eq!(format!("{:04X}", crc16(body.as_bytes())), crc);
    // Known CRC16-CCITT-FALSE example.
    assert_eq!(crc16(b"123456789"), 0x29B1);
    assert!(payload("email@exemplo.com", "x", "y").is_err());
}
