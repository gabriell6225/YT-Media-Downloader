//! Independent pre-publication check with the same verifier as the updater.
use base64::{engine::general_purpose::STANDARD, Engine};
use minisign_verify::{PublicKey, Signature};
use std::{env, fs};

fn decode(path: &str) -> String {
    let text = fs::read_to_string(path).expect("missing signing material");
    String::from_utf8(STANDARD.decode(text.trim()).expect("invalid base64")).expect("invalid UTF-8")
}

fn main() {
    let [_, key, file, version]: [String; 4] = env::args()
        .collect::<Vec<_>>()
        .try_into()
        .expect("public-key installer version");
    let key = PublicKey::decode(&decode(&key)).expect("public key");
    let signature = Signature::decode(&decode(&format!("{file}.sig"))).expect("signature");
    key.verify(&fs::read(file).expect("installer"), &signature, false)
        .expect("wrong signing identity or damaged installer");
    let versions: Vec<_> = signature
        .trusted_comment()
        .split('\t')
        .filter_map(|s| s.strip_prefix("version:"))
        .collect();
    assert_eq!(versions, [version], "wrong signed version");
    println!("Signature, signing identity and version verified");
}
