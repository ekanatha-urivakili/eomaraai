// What to do when an engine for pictures, videos or speech is missing. It depends on the computer that runs the engine,
// which can be another one than the device with this page. The script for the engines runs only on a Mac.

/** What to call the computer that runs the engine. */
export const hostName = (os?: string) => (os === 'macos' ? 'Mac' : os === 'windows' ? 'PC' : 'computer');

const program = (name: string, os?: string) => (os === 'windows' ? name + '.exe' : name);
const folder = (os?: string) => 'the engine folder (EOMARA_ENGINE' + (os === 'windows' ? ', or %LOCALAPPDATA%\\EomaraAI\\engine)' : ')');

const MISSING = {
  video: { what: 'Videos and GIFs are not set up yet: the video model of Eomara AI', files: 'the Wan 2.1 files', script: 'video' },
  images: { what: 'Pictures are not set up yet: the picture engine of Eomara AI', files: 'the files of FLUX.2 klein or Z-Image Turbo', script: 'flux' },
  flux: { what: 'Changing a photo needs the FLUX.2 klein model, which', files: 'the files of FLUX.2 klein', script: 'flux' },
};

/** Why pictures or videos cannot be made, and what to do about it. */
export function mediaSetupMessage(kind: keyof typeof MISSING, os?: string): string {
  const { what, files, script } = MISSING[kind];
  const how = os === 'macos' ? `Run: bash scripts/engines.sh ${script}`
    : `Put ${program('sd-server', os)} into bin and ${files} into models of ${folder(os)}, and start Eomara AI again. docs/STATUS.md lists the files.`;
  return `${what} is not on this ${hostName(os)}. ${how}`;
}

/** The same in a few words, below the name of a tool. */
export const mediaShortSetupMessage = (kind: 'video' | 'images', os?: string) => `Not set up yet: the ${kind === 'video' ? 'video' : 'picture'} engine of Eomara AI is not on this ${hostName(os)}`;

/** Below the name of an engine in a list. command: what gets it on a Mac. */
export const engineSetupHint = (command: string, os?: string) => (os === 'macos' ? `Not set up (${command})` : 'Not set up. docs/STATUS.md lists what it needs');

/** How to get voice input. */
export const voiceSetupMessage = (os?: string) => (os === 'macos'
  ? 'Get voice input once, about 0.2 GB: run bash scripts/engines.sh voice in the folder of Eomara AI, and start it again.'
  : `Get voice input once, about 0.2 GB: install ${program('whisper-cli', os)} from whisper.cpp (or name it in EOMARA_WHISPER), put ggml-small-q5_1.bin into models/whisper of ${folder(os)}, and start Eomara AI again.`);
