//! Remplacer l'app en entier, ou pas du tout.

use std::{fs, io, path::Path};

/// Met `new` à la place de `place`. Si quoi que ce soit échoue, l'app d'avant est toujours là.
/// `old` est l'endroit où elle attend d'être effacée.
pub fn replace(new: &Path, place: &Path, old: &Path) -> io::Result<()> {
    recover(place, old)?;
    if place.exists() {
        // Échoue sans rien changer si un programme se sert encore d'un seul de ses fichiers.
        fs::rename(place, old)?;
    }
    if let Err(error) = fs::rename(new, place) {
        if old.exists() {
            fs::rename(old, place)?;
        }
        return Err(error);
    }
    // Un antivirus en tient peut-être un morceau : ce sera pour la prochaine fois.
    let _ = fs::remove_dir_all(old);
    Ok(())
}

/// Après une coupure en plein remplacement : remet l'app d'avant si la nouvelle n'est pas là.
pub fn recover(place: &Path, old: &Path) -> io::Result<()> {
    if !old.exists() {
        return Ok(());
    }
    if place.exists() { fs::remove_dir_all(old) } else { fs::rename(old, place) }
}
