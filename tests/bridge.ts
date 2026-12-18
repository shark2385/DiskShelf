import { spawn } from 'node:child_process'
import { resolve } from 'node:path'
import { createInterface } from 'node:readline'
import type { Page } from '@playwright/test'

export async function connect(page: Page, stress = false) {
  const child = spawn(
    resolve(
      process.env.CARGO_TARGET_DIR || 'src-tauri/target',
      'debug/examples/qa_bridge' + (process.platform === 'win32' ? '.exe' : ''),
    ),
    stress ? ['--many-files'] : [],
    { stdio: ['pipe', 'pipe', 'inherit'] },
  )
  const calls = new Map<number, { resolve: (result: unknown) => void; reject: (e: Error) => void }>()
  let seq = 0
  createInterface({ input: child.stdout }).on('line', (line) => {
    const { id, result } = JSON.parse(line)
    const call = calls.get(id)
    calls.delete(id)
    if (result.Err) call?.reject(new Error(result.Err))
    else call?.resolve(result.Ok)
  })
  child.on('exit', () => {
    for (const call of calls.values()) call.reject(new Error('Bridge closed'))
  })
  page.on('close', () => child.stdin.end())
  await page.exposeFunction(
    'rustInvoke',
    (cmd: string, args: unknown) =>
      new Promise((resolve, reject) => {
        const id = ++seq
        calls.set(id, { resolve, reject })
        child.stdin.write(JSON.stringify({ id, cmd, args }) + '\n')
      }),
  )
  await page.addInitScript(() => {
    Object.assign(window, { __TAURI_INTERNALS__: { invoke: Reflect.get(window, 'rustInvoke') } })
  })
}
