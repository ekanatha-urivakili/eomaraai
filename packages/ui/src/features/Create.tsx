import { useEffect, useState } from 'react';
import { mediaShortSetupMessage } from '../lib/setup';
import { Icon, type IconName } from '../shell/Icon';
import { app, refreshModels } from '../state/app';
import { startWith } from '../state/chat';
import { useStore } from '../state/store';
import { CarouselStudio } from './studio/CarouselStudio';

const WAYS: { label: string; hint: string; long?: string; icon: IconName; prompt: string; needs: 'images' | 'video' }[] = [
  { label: 'Picture', hint: 'Describe it, or attach a photo and say what to change', icon: 'image', prompt: '/generate-image ', needs: 'images' },
  { label: 'In the style of', hint: 'Attach up to 4 examples and say what to draw', icon: 'spark', prompt: '/style-images ', needs: 'images' },
  { label: 'Remix a set', hint: 'From pictures or a link, in another theme', icon: 'grid', prompt: '/remix-images ', needs: 'images' },
  { label: 'GIF', hint: 'Up to three loops of about 2 seconds', icon: 'refresh', prompt: '/generate-gifs ', needs: 'video' },
  { label: 'Video', hint: 'A portrait clip of up to 5 seconds', long: 'A portrait clip of up to 30 seconds. Start with the length, such as 15s', icon: 'arrow-up', prompt: '/generate-video ', needs: 'video' },
];

type StudioMode = 'carousel' | 'media';

export function Create() {
  const models = useStore(app, (s) => s.models);
  const path = useStore(app, (s) => s.path);
  const [mode, setMode] = useState<StudioMode>(() => (path.includes('/create/media') ? 'media' : 'carousel'));
  useEffect(() => { void refreshModels(); }, []);

  return (
    <div className="page studio-page" data-scroller="1">
      <div className="studio-top">
        <div>
          <h1>Create Studio</h1>
          <p className="muted">Write a carousel with AI and download it for any network, or make pictures, GIFs and videos.</p>
        </div>
        <div className="studio-tabs" role="tablist" aria-label="Create Studio tools">
          <button
            type="button"
            role="tab"
            aria-selected={mode === 'carousel'}
            className={'btn sm' + (mode === 'carousel' ? ' primary' : '')}
            onClick={() => setMode('carousel')}
          >
            <Icon name="copy" size="sm" /> Carousel Studio
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={mode === 'media'}
            className={'btn sm' + (mode === 'media' ? ' primary' : '')}
            onClick={() => setMode('media')}
          >
            <Icon name="image" size="sm" /> Image &amp; Motion Lab
          </button>
        </div>
      </div>

      {mode === 'carousel' ? (
        <CarouselStudio />
      ) : (
        <div className="group" style={{ maxWidth: 720 }}>
          {WAYS.map((w) => (
            <button key={w.label} className="cell" type="button" onClick={() => void startWith(w.prompt)}>
              <Icon name={w.icon} />
              <span className="cell-main">
                <b>{w.label}</b>
                <small>{models && !models[w.needs] ? mediaShortSetupMessage(w.needs, models.host_os) : ((models?.video_max_seconds ?? 0) > 5 && w.long) || w.hint}</small>
              </span>
              <Icon name="chevron-r" size="sm" />
            </button>
          ))}
          <a className="cell" href="/app/carousel/index.html">
            <Icon name="copy" />
            <span className="cell-main">
              <b>Classic Carousel Page</b>
              <small>Standalone legacy slide builder</small>
            </span>
            <Icon name="chevron-r" size="sm" />
          </a>
        </div>
      )}
    </div>
  );
}
