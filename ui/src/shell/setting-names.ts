/** The names of the settings rows, used by the rows themselves and by search. */
export const SETTING = {
  menuBar: 'Menu bar icon',
  login: 'Open at login',
  theme: 'Theme',
  textSize: 'Text size',
  light: 'Landscape light',
  figures: 'Home figures',
  shortcuts: 'Shortcuts',
  engine: 'Engine',
  version: 'Version',
  dataFolder: 'Data folder',
  addDevice: 'Add a device',
  browser: 'Browser access',
  yourMac: 'Your Mac',
  connections: 'Connections',
  addConnection: 'Add connection',
  moduleAi: 'AI for each module',
  usage: 'Usage',
  google: 'Google account',
  applyPause: 'Pause applying',
  applyProfile: 'Profile',
  applyLimits: 'Limits',
  applyResumes: 'Resumes',
  applyLogins: 'Sign-ins',
  resumeAbout: 'About you',
  resumeKinds: 'Kinds of role',
  resumeSkills: 'Your skills',
} as const;

export const moduleRow = (module: string) => `${module} module`;
export const removeRow = (module: string) => `Remove ${module} data`;
