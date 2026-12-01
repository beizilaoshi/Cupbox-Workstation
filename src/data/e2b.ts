export type E2bConfig = {
  templateId: string
  timeoutSeconds: number
  hasKey: boolean
  connected: boolean
  sandboxId: string | null
}

export type E2bSandbox = {
  sandboxId: string
  templateId: string
  domain: string | null
  timeoutSeconds: number
}
