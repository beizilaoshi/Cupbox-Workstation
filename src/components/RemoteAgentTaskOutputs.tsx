import type { AgentTaskSummary } from '../data/agent'
import { downloadE2bTransfer, previewE2bDownload } from '../services/e2bGateway'
import { downloadSshTransfer, previewSshDownload } from '../services/sshGateway'
import { RemoteDownloadPanel } from './RemoteDownloadPanel'

export function RemoteAgentTaskOutputs({ tasks }: { tasks: AgentTaskSummary[] }) {
  const remoteTasks = tasks.filter((task) =>
    task.status !== 'running' &&
    (task.executionTarget === 'e2b' || task.executionTarget === 'ssh') &&
    Boolean(task.remoteDirectory),
  ).slice(0, 10)
  if (!remoteTasks.length) return null

  return <section className="agent-card agent-remote-outputs">
    <div className="agent-card-heading"><div><strong>远端任务产物</strong><small>扫描只列出候选文件；选择回传后仍会逐文件显示差异并请求批准</small></div><span className="agent-scope-tag">{remoteTasks.length} 个任务</span></div>
    {remoteTasks.map((task) => <div className="agent-remote-output-task" key={task.id}>
      <div className="agent-remote-output-heading"><strong>{task.executionTarget === 'e2b' ? 'E2B' : 'SSH'} · {task.status}</strong><code>{task.id}</code><small>{task.remoteDirectory}</small></div>
      {task.executionTarget === 'e2b' ? <RemoteDownloadPanel
        workspace={task.workspace}
        remoteDirectory={task.remoteDirectory!}
        label="E2B 任务目录"
        preview={previewE2bDownload}
        download={downloadE2bTransfer}
      /> : <RemoteDownloadPanel
        workspace={task.workspace}
        remoteDirectory={task.remoteDirectory!}
        label="SSH 任务目录"
        preview={previewSshDownload}
        download={downloadSshTransfer}
      />}
    </div>)}
  </section>
}
