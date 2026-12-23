use crate::{
    contract::{Phrase, PhraseEdit, SearchIndex},
    storage::{message, AppState, Library},
};
use chrono::Utc;
use clipboard_win::{raw, Clipboard};
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

impl Phrase {
    pub fn rank(&self) -> (Option<&str>, u32, &str) {
        (
            self.last_used_at.as_deref(),
            self.use_count,
            &self.created_at,
        )
    }

    pub fn reindex(&mut self) {
        self.search = SearchIndex::new(format!(
            "{} {} {}",
            self.title,
            self.keywords.join(" "),
            self.variants.join(" ")
        ));
    }
}

impl Library {
    fn phrase_index(&self, id: &str) -> Result<usize, String> {
        self.phrases
            .iter()
            .position(|p| p.id == id)
            .ok_or("找不到该短语".into())
    }

    fn commit_phrases(&mut self, app: &AppHandle, phrases: Vec<Phrase>) -> Result<(), String> {
        self.save_phrases(phrases).map_err(message)?;
        app.emit("phrase:changed", &self.phrases).map_err(message)
    }

    pub fn copy_phrase(
        &mut self,
        app: &AppHandle,
        owner: clipboard_win::types::HWND,
        id: &str,
    ) -> Result<(), String> {
        let index = self.phrase_index(id)?;
        let mut phrases = self.phrases.clone();
        let phrase = &mut phrases[index];
        let choices: Vec<_> = phrase
            .variants
            .iter()
            .filter(|text| Some(*text) != phrase.last_variant.as_ref())
            .collect();
        let text = fastrand::choice(choices).unwrap_or(&phrase.variants[0]);
        {
            let _clipboard = Clipboard::new_for(owner).map_err(message)?;
            raw::set_string(text).map_err(message)?;
        }
        phrase.last_variant = Some(text.clone());
        phrase.use_count += 1;
        phrase.updated_at = Utc::now().to_rfc3339();
        phrase.last_used_at = Some(phrase.updated_at.clone());
        self.commit_phrases(app, phrases)
    }
}

#[tauri::command]
pub fn list_phrases(state: State<AppState>) -> Vec<Phrase> {
    state.lock().unwrap().phrases.clone()
}

#[tauri::command]
pub fn upsert_phrase(
    app: AppHandle,
    state: State<AppState>,
    phrase: PhraseEdit,
) -> Result<Phrase, String> {
    let mut library = state.lock().unwrap();
    let mut phrases = library.phrases.clone();
    let now = Utc::now().to_rfc3339();
    let saved = match phrase.id {
        Some(id) => {
            let current = &mut phrases[library.phrase_index(&id)?];
            current.title = phrase.title;
            current.keywords = phrase.keywords;
            current.variants = phrase.variants;
            current.updated_at = now;
            current
        }
        None => phrases.push_mut(Phrase {
            id: Uuid::new_v4().to_string(),
            title: phrase.title,
            keywords: phrase.keywords,
            variants: phrase.variants,
            use_count: 0,
            last_used_at: None,
            created_at: now.clone(),
            updated_at: now,
            search: SearchIndex::default(),
            last_variant: None,
        }),
    };
    saved.reindex();
    let result = saved.clone();
    library.commit_phrases(&app, phrases)?;
    Ok(result)
}

#[tauri::command]
pub fn delete_phrase(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    let mut library = state.lock().unwrap();
    let index = library.phrase_index(&id)?;
    let mut phrases = library.phrases.clone();
    phrases.remove(index);
    library.commit_phrases(&app, phrases)
}
