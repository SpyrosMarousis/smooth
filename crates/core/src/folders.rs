//! Folders of apps in Start: what dropping one thing on another does.
use crate::layout::move_item;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Folder {
    pub id: u32,
    pub name: String,
    pub apps: Vec<String>,
}

/// How a folder of the user is named in a list of apps.
const PREFIX: &str = "folder:";

impl Folder {
    pub fn key(&self) -> String {
        format!("{PREFIX}{}", self.id)
    }
}
pub fn is_folder(key: &str) -> bool {
    key.starts_with(PREFIX)
}
pub fn find<'a>(folders: &'a [Folder], key: &str) -> Option<&'a Folder> {
    folders.iter().find(|f| f.key() == key)
}
pub fn contains(folders: &[Folder], app: &str) -> bool {
    folders.iter().any(|f| f.apps.iter().any(|a| a == app))
}

/// A number no folder of either list has.
pub fn next_id(a: &[Folder], b: &[Folder]) -> u32 {
    a.iter().chain(b).map(|f| f.id).max().map_or(1, |n| n + 1)
}

/// An app was dropped on `target`: it joins that folder, or the two make a new one.
/// Says which folder it is in now.
pub fn combine(folders: &mut Vec<Folder>, id: u32, name: &str, dragged: &str, target: &str) -> Option<String> {
    // No folders in folders.
    if dragged == target || is_folder(dragged) {
        return None;
    }
    if let Some(f) = folders.iter_mut().find(|f| f.key() == target) {
        if !f.apps.iter().any(|a| a == dragged) {
            f.apps.push(dragged.into());
        }
        return Some(f.key());
    }
    let f = Folder { id, name: name.into(), apps: vec![target.into(), dragged.into()] };
    let key = f.key();
    folders.push(f);
    Some(key)
}

/// The same in a list that has an order of its own, such as the pins.
pub fn combine_in(list: &mut Vec<String>, folders: &mut Vec<Folder>, id: u32, name: &str, dragged: &str, target: &str) {
    let Some(key) = combine(folders, id, name, dragged, target) else { return };
    list.retain(|x| x != dragged);
    if let Some(x) = list.iter_mut().find(|x| *x == target) {
        *x = key;
    }
}

/// Take an app out of its folder. A folder with one app left is no folder; then this says which it
/// was and what remained.
pub fn take_out(folders: &mut Vec<Folder>, app: &str) -> Option<(String, Option<String>)> {
    let i = folders.iter().position(|f| f.apps.iter().any(|a| a == app))?;
    folders[i].apps.retain(|a| a != app);
    if folders[i].apps.len() > 1 {
        return None;
    }
    let f = folders.remove(i);
    Some((f.key(), f.apps.into_iter().next()))
}

/// Take an app out of its folder and keep the order of the list: it lands behind the folder.
pub fn take_out_in(list: &mut Vec<String>, folders: &mut Vec<Folder>, app: &str) {
    let Some(key) = folders.iter().find(|f| f.apps.iter().any(|a| a == app)).map(Folder::key) else { return };
    let gone = take_out(folders, app);
    let Some(i) = list.iter().position(|x| *x == key) else { return list.push(app.into()) };
    match gone {
        // The one that stayed takes the place of the folder.
        Some((_, rest)) => {
            list.splice(i..=i, rest.into_iter().chain([app.to_string()]));
        }
        None => list.insert(i + 1, app.into()),
    }
}

/// The apps go back where their folder was.
pub fn dissolve_in(list: &mut Vec<String>, folders: &mut Vec<Folder>, key: &str) {
    let Some(i) = folders.iter().position(|f| f.key() == key) else { return };
    let f = folders.remove(i);
    if let Some(at) = list.iter().position(|x| x == key) {
        list.splice(at..=at, f.apps);
    }
}

/// `dragged` takes the place of `target`, and what is in between moves up.
pub fn reorder(list: &mut Vec<String>, dragged: &str, target: &str) {
    let at = |k: &str| list.iter().position(|x| x == k);
    if let (Some(a), Some(b)) = (at(dragged), at(target)) {
        move_item(list, a, b);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn v(s: &str) -> Vec<String> {
        s.split(' ').map(String::from).collect()
    }

    #[test]
    fn one_app_dropped_on_another_makes_a_folder_in_its_place() {
        let (mut list, mut f) = (v("a b c d"), vec![]);
        combine_in(&mut list, &mut f, 1, "New", "d", "b");
        assert_eq!(list, v("a folder:1 c"));
        assert_eq!(f[0].apps, v("b d"));
        combine_in(&mut list, &mut f, 2, "New", "a", "folder:1");
        assert_eq!((list, f.len()), (v("folder:1 c"), 1));
        assert_eq!(f[0].apps, v("b d a"));
    }

    #[test]
    fn a_folder_does_not_go_into_anything() {
        let (mut list, mut f) = (v("folder:1 c"), vec![Folder { id: 1, name: "x".into(), apps: v("a b") }]);
        combine_in(&mut list, &mut f, 2, "New", "folder:1", "c");
        assert_eq!((list, f.len()), (v("folder:1 c"), 1));
    }

    #[test]
    fn a_folder_with_one_app_left_is_that_app_again() {
        let (mut list, mut f) = (v("x folder:1 y"), vec![Folder { id: 1, name: "n".into(), apps: v("a b c") }]);
        take_out_in(&mut list, &mut f, "c");
        assert_eq!(list, v("x folder:1 c y"));
        take_out_in(&mut list, &mut f, "a");
        assert_eq!(list, v("x b a c y"));
        assert!(f.is_empty());
    }

    #[test]
    fn removing_a_folder_keeps_its_apps() {
        let (mut list, mut f) = (v("x folder:1 y"), vec![Folder { id: 1, name: "n".into(), apps: v("a b") }]);
        dissolve_in(&mut list, &mut f, "folder:1");
        assert_eq!(list, v("x a b y"));
        assert!(f.is_empty());
    }

    #[test]
    fn dragged_takes_the_place_of_the_target() {
        let mut list = v("a b c d");
        reorder(&mut list, "a", "c");
        assert_eq!(list, v("b c a d"));
        reorder(&mut list, "d", "b");
        assert_eq!(list, v("d b c a"));
    }

    #[test]
    fn folders_survive_being_saved() {
        use crate::config::{Config, Grouping};
        let mut c = Config::default();
        let f = Folder { id: 3, name: "Uni".into(), apps: v("a b") };
        c.bar.start_pins = Some(vec![f.key()]);
        c.bar.icons.insert("a".into(), "b".into());
        c.bar.start_folders = vec![f.clone()];
        c.bar.app_folders = vec![f.clone()];
        c.search.grouping = Grouping::Manual;
        let back = Config::parse(&toml::to_string(&c).unwrap());
        assert_eq!((back.bar.start_folders, back.bar.app_folders), (vec![f.clone()], vec![f]));
        assert_eq!((back.search.grouping, back.bar.start_pins), (Grouping::Manual, c.bar.start_pins));
    }

    #[test]
    fn numbers_are_not_reused_across_both_lists() {
        let f = |id| Folder { id, ..Default::default() };
        assert_eq!(next_id(&[], &[]), 1);
        assert_eq!(next_id(&[f(2)], &[f(5)]), 6);
    }
}
