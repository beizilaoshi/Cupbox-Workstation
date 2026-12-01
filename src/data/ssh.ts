export type SshConfig = {
  host: string
  username: string
  port: number
  keyPath: string
  remoteDirectory: string
  configured: boolean
  hasPassword: boolean
}
