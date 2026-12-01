import type { ReactNode, SVGProps } from 'react'

export type IconName = 'box' | 'folder' | 'search' | 'plus' | 'grid' | 'git' | 'plug' | 'settings' | 'chevron' | 'spark' | 'terminal' | 'activity' | 'check' | 'lock' | 'arrow' | 'command' | 'clock' | 'layers' | 'cloud'

const paths: Record<IconName, ReactNode> = {
  box: <><path d="m12 3 8 4.5v9L12 21l-8-4.5v-9L12 3Z"/><path d="m4.3 7.7 7.7 4.5 7.7-4.5M12 12.2V21"/></>,
  folder: <path d="M3 7.5A1.5 1.5 0 0 1 4.5 6H10l2 2h7.5A1.5 1.5 0 0 1 21 9.5v8a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5z"/>,
  search: <><circle cx="10.8" cy="10.8" r="6.3"/><path d="m15.5 15.5 4 4"/></>,
  plus: <><path d="M12 5v14M5 12h14"/></>,
  grid: <><rect x="4" y="4" width="6" height="6" rx="1"/><rect x="14" y="4" width="6" height="6" rx="1"/><rect x="4" y="14" width="6" height="6" rx="1"/><rect x="14" y="14" width="6" height="6" rx="1"/></>,
  git: <><circle cx="6" cy="5" r="2"/><circle cx="18" cy="6" r="2"/><circle cx="6" cy="19" r="2"/><path d="M6 7v10m12-9v2a4 4 0 0 1-4 4H10a4 4 0 0 0-4 4"/></>,
  plug: <><path d="M9 7V4m6 3V4M7 7h10v4a5 5 0 0 1-5 5h0a5 5 0 0 1-5-5zM12 16v4"/></>,
  settings: <><circle cx="12" cy="12" r="3"/><path d="m19.4 15 .1.1 1.1.8-1.1 1.9-1.3-.5a7.5 7.5 0 0 1-1.4.8l-.2 1.4h-2.2l-.3-1.4a7.5 7.5 0 0 1-1.4-.8l-1.3.5-1.1-1.9 1.1-.8a7.3 7.3 0 0 1 0-1.6l-1.1-.8 1.1-1.9 1.3.5a7.5 7.5 0 0 1 1.4-.8l.3-1.4h2.2l.2 1.4a7.5 7.5 0 0 1 1.4.8l1.3-.5 1.1 1.9-1.1.8a7.3 7.3 0 0 1 0 1.5Z" transform="translate(-2 -1)"/></>,
  chevron: <path d="m9 18 6-6-6-6"/>,
  spark: <><path d="m12 3 1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8L12 3Z"/><path d="m19 15 .9 2.1L22 18l-2.1.9L19 21l-.9-2.1L16 18l2.1-.9L19 15Z"/></>,
  terminal: <path d="m5 7 5 5-5 5m7 0h7"/>,
  activity: <path d="M3 12h4l3-8 4 16 3-8h4"/>,
  check: <path d="m5 12 4 4L19 6"/>,
  lock: <><rect x="5" y="10" width="14" height="11" rx="2"/><path d="M8 10V7a4 4 0 1 1 8 0v3"/></>,
  arrow: <><path d="M5 12h14m-6-6 6 6-6 6"/></>,
  command: <><path d="M9 7V5a2 2 0 1 0-2 2h10a2 2 0 1 0-2-2v14a2 2 0 1 0 2-2H7a2 2 0 1 0 2 2z"/></>,
  clock: <><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/></>,
  layers: <><path d="m12 3 9 5-9 5-9-5 9-5Z"/><path d="m3 12 9 5 9-5M3 16l9 5 9-5"/></>,
  cloud: <path d="M7 18h10a4 4 0 0 0 .4-8A5.5 5.5 0 0 0 7 8.2 4.9 4.9 0 0 0 7 18Z"/>,
}

export function Icon({ name, ...props }: SVGProps<SVGSVGElement> & { name: IconName }) {
  return <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" {...props}>{paths[name]}</svg>
}
