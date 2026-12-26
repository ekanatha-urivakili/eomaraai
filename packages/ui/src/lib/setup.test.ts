import { describe, expect, it } from 'vitest';
import { engineSetupHint, hostName, mediaSetupMessage, mediaShortSetupMessage, voiceSetupMessage } from './setup';

describe('what to do when an engine is missing', () => {
  it('names the computer that runs the engine', () => {
    expect(['macos', 'windows', 'linux', undefined].map(hostName)).toEqual(['Mac', 'PC', 'computer', 'computer']);
    expect(mediaShortSetupMessage('video', 'windows')).toBe('Not set up yet: the video engine of Eomara AI is not on this PC');
    expect(mediaShortSetupMessage('images', 'linux')).toBe('Not set up yet: the picture engine of Eomara AI is not on this computer');
  });

  it('names the script only on a Mac, where it runs', () => {
    expect(mediaSetupMessage('video', 'macos')).toMatch(/not on this Mac\. Run: bash scripts\/engines\.sh video$/);
    expect(mediaSetupMessage('flux', 'macos')).toContain('engines.sh flux');
    expect(voiceSetupMessage('macos')).toContain('engines.sh voice');
    expect(engineSetupHint('brew install ffmpeg', 'macos')).toBe('Not set up (brew install ffmpeg)');
    expect(engineSetupHint('brew install ffmpeg', 'windows')).not.toContain('brew');
    for (const os of ['windows', 'linux', undefined]) {
      for (const text of [...(['video', 'images', 'flux'] as const).map((kind) => mediaSetupMessage(kind, os)), voiceSetupMessage(os)]) {
        expect(text).not.toMatch(/Mac|engines\.sh/);
        expect(text).toContain('EOMARA_ENGINE');
      }
    }
  });

  it('says where the files go', () => {
    expect(mediaSetupMessage('images', 'windows')).toContain('Put sd-server.exe into bin');
    expect(mediaSetupMessage('images', 'windows')).toContain('%LOCALAPPDATA%\\EomaraAI\\engine');
    expect(mediaSetupMessage('images', 'linux')).toContain('Put sd-server into bin');
    expect(voiceSetupMessage('windows')).toContain('whisper-cli.exe');
    expect(voiceSetupMessage('linux')).not.toMatch(/\.exe|LOCALAPPDATA/);
  });
});
