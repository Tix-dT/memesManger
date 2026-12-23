import { invoke as tauriInvoke } from '@tauri-apps/api/core'
import { listen as tauriListen } from '@tauri-apps/api/event'
import type { Commands, Events } from '../types/contract'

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
