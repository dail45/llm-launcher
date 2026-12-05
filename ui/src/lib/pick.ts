import { api } from './api'

export type PickPathResult = {
  supported: boolean
  path: string | null
}

export async function pickPath(opts: {
  kind: 'dir' | 'file'
  title?: string
  start_dir?: string
  filter_name?: string
  ext?: string
}): Promise<PickPathResult> {
  try {
    const res = await api.post('/api/system/pick-path', opts)
    return { supported: Boolean(res?.supported), path: res?.path ?? null }
  } catch {
    return { supported: false, path: null }
  }
}
