import { invoke as tauriInvoke } from '@tauri-apps/api/core'
import { listen as tauriListen } from '@tauri-apps/api/event'
import type { AiConnection, Commands, Events, Meme, PhraseEdit } from '../types/contract'

type ParametersFor<K extends keyof Commands> =
  Commands[K]['args'] extends Record<string, never> ? [] :
  {} extends Commands[K]['args'] ? [args?: Commands[K]['args']] :
  [args: Commands[K]['args']]

export function invoke<K extends keyof Commands>(command: K, ...args: ParametersFor<K>) {
  return tauriInvoke<Commands[K]['result']>(command, args[0])
}

export function listen<K extends keyof Events>(event: K, receive: (payload: Events[K]) => void) {
  return tauriListen<Events[K]>(event, message => receive(message.payload))
}

export function listPhrases() {
  return invoke('list_phrases')
}

export function upsertPhrase(phrase: PhraseEdit) {
  return invoke('upsert_phrase', { phrase })
}

export function deletePhrase(id: string) {
  return invoke('delete_phrase', { id })
}

export function searchMemes(query: string, limit?: number) {
  return invoke('search_memes', { query, limit })
}

export function searchPhrases(query: string, limit?: number) {
  return invoke('search_phrases', { query, limit })
}

export function executeQuickMeme(id: string, instantSend: boolean) {
  return invoke('execute_quick_meme', { id, instantSend })
}

export function executeQuickPhrase(id: string, instantSend: boolean) {
  return invoke('execute_quick_phrase', { id, instantSend })
}

export function reloadGlobalShortcuts() {
  return invoke('reload_global_shortcuts')
}

export function hideQuickWindow() {
  return invoke('hide_quick_window')
}

export function focusQuickWindow() {
  return invoke('focus_quick_window')
}

export function classifyMemeWithAi(id: string) {
  return invoke('classify_meme_with_ai', { id })
}

export function testAiConnection(connection: AiConnection) {
  return invoke('test_ai_connection', { connection })
}

export function onMemeAiUpdated(receive: (meme: Meme) => void) {
  return listen('meme:ai-updated', receive)
}
