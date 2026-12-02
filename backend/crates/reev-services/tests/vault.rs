use reev_services::cipher::Cipher;
use reev_services::credential::CredentialService;
use reev_services::vault::VaultSecrets;
use std::sync::Arc;

#[test]
fn vault_get_set_delete_and_isolation() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("credentials.json");
    let cs = Arc::new(CredentialService::new(file.clone(), Cipher::from_secret("k")));
    let v = VaultSecrets(cs.clone());
    assert_eq!(v.get("github").unwrap(), None);
    v.set("github", "tok").unwrap();
    assert_eq!(v.get("github").unwrap().as_deref(), Some("tok"));
    assert_eq!(v.get("  ").unwrap(), None);
    assert!(!std::fs::read_to_string(&file).unwrap().contains("tok"));
    assert_eq!(cs.load("github").unwrap(), None); // no collision with plain credential keys
    v.delete("github").unwrap();
    assert_eq!(v.get("github").unwrap(), None);
}
