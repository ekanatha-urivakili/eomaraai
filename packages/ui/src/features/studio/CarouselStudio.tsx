import { useCallback, useEffect, useId, useMemo, useRef, useState, type ChangeEvent, type FormEvent, type KeyboardEvent } from 'react';
import { api, asMe, checkFetchError, currentUserHeader, messageOf } from '../../api/client';
import { Icon } from '../../shell/Icon';
import { app, toast } from '../../state/app';
import { useStore } from '../../state/store';
import { studio } from '../../state/studio';
import { TemplateBox, type Template } from './TemplateBox';
import { buildSlidesPdf, buildZip, dataUrlToBytes, triggerDownload } from './engine/exporter';
import { renderSlide } from './engine/layouts';
import { autoPaginateText, createCanvasMeasurer } from './engine/paginator';
import { contentOf, formatFor, themeFromReference, themeOf, toReference } from './engine/reference';
import { FORMAT_LIST, FORMATS, LAYOUT_LABELS, RECIPES, THEME_LIST } from './engine/themes';
import type {
  BrandKit,
  BrandKitConfig,
  CounterStyle,
  Density,
  FormatId,
  LayoutId,
  Reference,
  SavedCarousel,
  SavedTemplate,
  Slide,
  ThemeId,
} from './engine/types';

const DEFAULT_BRAND: BrandKitConfig = {
  author: '',
  handle: '',
  tagline: '',
  accent: '',
  background: '',
  counterStyle: 'fraction',
  showSwipe: true,
  seamlessBridge: false,
};

/** As many slides as a post on the networks can have, and as the engine keeps. */
const MOST_SLIDES = 20;
const MOST_TEXT = 32768;
function selectWithKeys(event: KeyboardEvent<HTMLButtonElement>) {
  const buttons = Array.from(event.currentTarget.parentElement?.querySelectorAll('button') ?? []);
  const at = buttons.indexOf(event.currentTarget);
  let next: number;
  switch (event.key) {
    case 'ArrowLeft': next = (at + buttons.length - 1) % buttons.length; break;
    case 'ArrowRight': next = (at + 1) % buttons.length; break;
    case 'ArrowUp': case 'ArrowDown':
      if (event.currentTarget.getAttribute('role') !== 'radio') return;
      next = (at + buttons.length + (event.key === 'ArrowUp' ? -1 : 1)) % buttons.length;
      break;
    case 'Home': next = 0; break;
    case 'End': next = buttons.length - 1; break;
    default: return;
  }
  event.preventDefault();
  buttons[next]?.focus();
  buttons[next]?.click();
}
const TONES = ['executive', 'educational', 'storytelling', 'technical', 'punchy'] as const;

export function CarouselStudio() {
  const slidePreview = useId();
  const models = useStore(app, (s) => s.models);
  const user = useStore(app, (s) => s.user);

  const [rawText, setRawText] = useState(RECIPES[0]!.sample);
  const [title, setTitle] = useState('5 Habits That Make Local AI 10× Faster');
  const [format, setFormat] = useState<FormatId>('portrait');
  const [themeId, setThemeId] = useState<ThemeId>('editorial');
  const [density, setDensity] = useState<Density>('balanced');
  const [brand, setBrand] = useState<BrandKitConfig>(() => ({
    ...DEFAULT_BRAND,
    author: user?.email?.split('@')[0] || '',
  }));

  const [slides, setSlides] = useState<Slide[]>(() =>
    autoPaginateText(RECIPES[0]!.sample, 'portrait', 'balanced'),
  );
  const [active, setActive] = useState(0);
  const [manualOverride, setManualOverride] = useState(false);
  const [label, setLabel] = useState('');
  const [status, setStatus] = useState('Paste any text to auto-fit across slides.');
  const [fits, setFits] = useState(true);

  // AI Draft controls
  const [showAi, setShowAi] = useState(false);
  const [aiSource, setAiSource] = useState<'brief' | 'news' | 'x'>('brief');
  const [aiCount, setAiCount] = useState(5);
  const [aiTone, setAiTone] = useState<(typeof TONES)[number]>('educational');
  const [aiModel, setAiModel] = useState('');
  const [aiBusy, setAiBusy] = useState(false);

  // Saved projects, brand kits, and editable templates
  const [savedId, setSavedId] = useState<string | null>(null);
  const [savedList, setSavedList] = useState<SavedCarousel[]>([]);
  const [kits, setKits] = useState<BrandKit[]>([]);
  const [activeKitId, setActiveKitId] = useState<string>('');
  const [savedTemplates, setSavedTemplates] = useState<SavedTemplate[]>([]);
  const [activeTemplateId, setActiveTemplateId] = useState<string>('');
  const [showCustomize, setShowCustomize] = useState(false);
  const [templateSaveStates, setTemplateSaveStates] = useState<Record<string, 'saving' | 'saved' | 'error'>>({});
  const [tplPrompt, setTplPrompt] = useState('');
  const [tplRefining, setTplRefining] = useState(false);
  const [saving, setSaving] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [showBrand, setShowBrand] = useState(false);
  const [showSaved, setShowSaved] = useState(false);
  const fromChat = useStore(studio, (s) => s.file);
  const [showTemplate, setShowTemplate] = useState(!!fromChat);
  useEffect(() => { if (fromChat) setShowTemplate(true); }, [fromChat]);

  // Loaded HTMLImageElement cache for per-slide uploaded backgrounds
  const [bgImage, setBgImage] = useState<HTMLImageElement | null>(null);

  const canvasRef = useRef<HTMLCanvasElement>(null);
  const abortRef = useRef<AbortController | null>(null);
  const photoInputRef = useRef<HTMLInputElement>(null);
  const kitInitializedRef = useRef(false);
  const pendingTemplates = useRef(new Map<string, { template: SavedTemplate; timer: number }>());
  const savingTemplates = useRef(new Map<string, Promise<boolean>>());
  const activeTemplate = useRef(activeTemplateId);
  useEffect(() => { activeTemplate.current = activeTemplateId; }, [activeTemplateId]);

  const flushTemplate = useCallback((id: string): Promise<boolean> => {
    const pending = pendingTemplates.current.get(id);
    const previous = savingTemplates.current.get(id);
    if (!pending) return previous ?? Promise.resolve(true);
    window.clearTimeout(pending.timer);
    pendingTemplates.current.delete(id);
    const { template } = pending;
    const saving: Promise<boolean> = (previous ?? Promise.resolve()).then(async () => {
      try {
        const { template: saved } = await api<{ template: SavedTemplate }>(`/api/studio/templates/${id}`, 'PATCH', {
          name: template.name,
          format: template.format,
          config: template.config,
        });
        if (!pendingTemplates.current.has(id) && savingTemplates.current.get(id) === saving) {
          setSavedTemplates((list) => list.map((item) => item.id === id ? saved : item));
          setTemplateSaveStates((states) => ({ ...states, [id]: 'saved' }));
        }
        return true;
      } catch (err) {
        if (!pendingTemplates.current.has(id) && savingTemplates.current.get(id) === saving) {
          setTemplateSaveStates((states) => ({ ...states, [id]: 'error' }));
        }
        toast('Could not auto-save template: ' + messageOf(err));
        return false;
      } finally {
        if (savingTemplates.current.get(id) === saving) savingTemplates.current.delete(id);
      }
    });
    savingTemplates.current.set(id, saving);
    return saving;
  }, []);

  useEffect(() => () => {
    abortRef.current?.abort();
    for (const id of pendingTemplates.current.keys()) void flushTemplate(id);
  }, [flushTemplate]);
  const currentSlide = slides[active] ?? slides[0] ?? null;
  const spec = FORMATS[format];
  const activeSavedTemplate = savedTemplates.find((t) => t.id === activeTemplateId) ?? null;
  const theme = activeSavedTemplate
    ? themeFromReference(activeSavedTemplate.config)
    : themeOf(themeId, brand);
  const themes = brand.reference && !activeSavedTemplate ? [themeOf('reference', brand), ...THEME_LIST] : THEME_LIST;

  const measurer = useMemo(() => createCanvasMeasurer(theme.bodyFont), [theme.bodyFont]);

  // Load saved carousels, brand kits, and saved templates for current user
  const refreshLibrary = useCallback(async () => {
    try {
      const [cRes, kRes, tRes] = await Promise.all([
        api<{ carousels: SavedCarousel[] }>('/api/studio/carousels'),
        api<{ brand_kits: BrandKit[] }>('/api/studio/brand-kits'),
        api<{ templates: SavedTemplate[] }>('/api/studio/templates'),
      ]);
      setSavedList(cRes.carousels ?? []);
      const list = kRes.brand_kits ?? [];
      setKits(list);
      const tList = tRes.templates ?? [];
      setSavedTemplates((previous) => tList.map((item) =>
        pendingTemplates.current.has(item.id) || savingTemplates.current.has(item.id)
          ? previous.find((local) => local.id === item.id) ?? item
          : item));
      if (!kitInitializedRef.current) {
        kitInitializedRef.current = true;
        const def = list.find((k) => k.is_default);
        if (def) {
          setActiveKitId(def.id);
          setBrand((b) => ({ ...DEFAULT_BRAND, ...b, ...def.config }));
        }
        const wantTpl = new URLSearchParams(window.location.search).get('template');
        if (wantTpl) {
          const found = tList.find((t) => t.id === wantTpl);
          if (found) {
            setActiveTemplateId(found.id);
            setThemeId('reference');
            setFormat(found.format);
            setBrand((b) => ({ ...b, accent: '', background: '', reference: found.config }));
            setShowCustomize(true);
          }
        }
      }
    } catch {
      /* optional offline tolerance */
    }
  }, []);

  useEffect(() => {
    void refreshLibrary();
  }, [refreshLibrary]);

  // Auto-paginate whenever rawText, format, or density changes (unless user explicitly switched to manual slide editing)
  useEffect(() => {
    if (manualOverride) return;
    const all = autoPaginateText(rawText, format, density, measurer, 400);
    const next = all.slice(0, MOST_SLIDES);
    setSlides(next);
    setActive((prev) => Math.min(prev, Math.max(0, next.length - 1)));
    if (next[0]?.title) setTitle(next[0].title.slice(0, 100));
    setStatus(
      next.length > 0
        ? `Auto-fitted into ${next.length} ${next.length === 1 ? 'slide' : 'slides'} (${spec.width} × ${spec.height}).${all.length > next.length ? ` The text is long enough for ${all.length}, so the rest was left out.` : ''}`
        : 'Paste text above to generate slides.',
    );
  }, [rawText, format, density, measurer, manualOverride, spec.width, spec.height]);

  // Load slide background image if present
  useEffect(() => {
    const src = currentSlide?.imageDataUrl;
    if (!src) {
      setBgImage(null);
      return;
    }
    const img = new Image();
    img.onload = () => setBgImage(img);
    img.onerror = () => setBgImage(null);
    img.src = src;
  }, [currentSlide?.imageDataUrl]);

  // Render active slide on canvas
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !currentSlide) return;
    const res = renderSlide(canvas, {
      slide: currentSlide,
      index: active,
      total: slides.length,
      format,
      themeId,
      density,
      brand,
      label,
      bgImage,
    });
    setFits(res.fits);
  }, [currentSlide, active, slides.length, format, themeId, density, brand, label, bgImage]);

  const applyRecipe = (recipeId: string) => {
    const r = RECIPES.find((x) => x.id === recipeId);
    if (!r) return;
    setManualOverride(false);
    if (themeId !== 'reference') setThemeId(r.theme);
    setFormat(r.format);
    setRawText(r.sample);
    setSavedId(null);
    setActive(0);
    setLabel('');
  };

  const updateSlide = (patch: Partial<Slide>) => {
    setManualOverride(true);
    setSlides((prev) => prev.map((s, i) => (i === active ? { ...s, ...patch } : s)));
  };

  const addSlide = () => {
    setManualOverride(true);
    const created: Slide = {
      id: `slide-${Date.now()}`,
      layout: 'standard_body',
      title: `Slide ${slides.length + 1}`,
      lines: ['Add your key point here.'],
    };
    const next = [...slides];
    next.splice(active + 1, 0, created);
    setSlides(next);
    setActive(active + 1);
  };

  const removeSlide = () => {
    if (slides.length <= 1) return;
    setManualOverride(true);
    const next = slides.filter((_, i) => i !== active);
    setSlides(next);
    setActive(Math.max(0, active - 1));
  };

  const moveSlide = (delta: -1 | 1) => {
    const target = active + delta;
    if (target < 0 || target >= slides.length) return;
    setManualOverride(true);
    const next = [...slides];
    const [item] = next.splice(active, 1);
    next.splice(target, 0, item!);
    setSlides(next);
    setActive(target);
  };

  const onPhotoUpload = (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === 'string') {
        updateSlide({ imageDataUrl: reader.result });
        if (themeId !== 'photo-backdrop') setThemeId('photo-backdrop');
      }
    };
    reader.readAsDataURL(file);
    e.target.value = '';
  };

  const runAiDraft = async (e: FormEvent) => {
    e.preventDefault();
    if (aiBusy) return;
    if (aiSource === 'brief' && !rawText.trim()) {
      setStatus('Paste a brief or notes in the big textbox first.');
      return;
    }
    const controller = new AbortController();
    abortRef.current = controller;
    setAiBusy(true);
    setStatus(aiSource === 'brief' ? 'Drafting structured slides with the model…' : 'Fetching current trends…');
    try {
      const who = currentUserHeader();
      const resp = await fetch('/api/carousel', {
        method: 'POST',
        headers: { ...asMe(), 'Content-Type': 'application/json' },
        credentials: 'same-origin',
        signal: controller.signal,
        body: JSON.stringify({
          source: aiSource,
          brief: aiSource === 'brief' ? rawText : '',
          model: aiModel,
          count: aiCount,
          tone: aiTone,
        }),
      });
      await checkFetchError(resp, who);
      const data = (await resp.json().catch(() => ({}))) as {
        slides?: { title: string; lines: string[]; url?: string }[];
        label?: string;
        error?: string;
      };
      if (!data.slides?.length) {
        throw new Error(data.error || 'No slides were returned.');
      }
      const next: Slide[] = data.slides.map((s, i, arr) => ({
        id: `ai-${i + 1}`,
        layout: i === 0 ? 'cover_hook' : i === arr.length - 1 ? 'cta_closing' : 'standard_body',
        title: s.title,
        lines: s.lines,
        url: s.url,
      }));
      setManualOverride(true);
      setSlides(next);
      setLabel(data.label || '');
      setActive(0);
      if (next[0]?.title) setTitle(next[0].title);
      setStatus(`${next.length} AI slides ready to edit.`);
    } catch (err) {
      if ((err as Error).name === 'AbortError') setStatus('Stopped.');
      else setStatus(messageOf(err));
    } finally {
      abortRef.current = null;
      setAiBusy(false);
    }
  };

  const renderAllSlides = async (mime: 'image/png' | 'image/jpeg'): Promise<Uint8Array[]> => {
    const off = document.createElement('canvas');
    off.width = spec.width;
    off.height = spec.height;
    const out: Uint8Array[] = [];

    for (let i = 0; i < slides.length; i++) {
      const s = slides[i]!;
      let img: HTMLImageElement | null = null;
      if (s.imageDataUrl) {
        img = await new Promise<HTMLImageElement | null>((resolve) => {
          const el = new Image();
          el.onload = () => resolve(el);
          el.onerror = () => resolve(null);
          el.src = s.imageDataUrl!;
        });
      }
      renderSlide(off, {
        slide: s,
        index: i,
        total: slides.length,
        format,
        themeId,
        density,
        brand,
        label,
        bgImage: img,
      });
      const dataUrl = off.toDataURL(mime, mime === 'image/jpeg' ? 0.92 : undefined);
      out.push(dataUrlToBytes(dataUrl));
    }
    return out;
  };

  const downloadZip = async () => {
    if (!slides.length || exporting) return;
    setExporting(true);
    setStatus('Rendering PNG bundle…');
    try {
      const pngs = await renderAllSlides('image/png');
      const slug = (title || 'carousel').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'carousel';
      const zipBytes = buildZip(
        pngs.map((bytes, i) => ({
          name: `${slug}-slide-${String(i + 1).padStart(2, '0')}.png`,
          bytes,
        })),
      );
      triggerDownload(zipBytes, `${slug}-slides.zip`, 'application/zip');
      setStatus(`Downloaded ${slides.length} PNGs (${spec.width} × ${spec.height}) as ZIP.`);
    } catch (err) {
      setStatus('Could not export ZIP: ' + messageOf(err));
    } finally {
      setExporting(false);
    }
  };

  const downloadPdf = async () => {
    if (!slides.length || exporting) return;
    setExporting(true);
    setStatus('Building LinkedIn PDF…');
    try {
      const jpegs = await renderAllSlides('image/jpeg');
      const pdfBytes = buildSlidesPdf(jpegs.map((jpegBytes) => ({ jpegBytes, width: spec.width, height: spec.height })));
      const slug = (title || 'carousel').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'carousel';
      triggerDownload(pdfBytes, `${slug}-carousel.pdf`, 'application/pdf');
      setStatus(`Exported ${slides.length}-page LinkedIn PDF.`);
    } catch (err) {
      setStatus('Could not export PDF: ' + messageOf(err));
    } finally {
      setExporting(false);
    }
  };

  const downloadCurrentPng = () => {
    const canvas = canvasRef.current;
    if (!canvas || !currentSlide) return;
    const bytes = dataUrlToBytes(canvas.toDataURL('image/png'));
    triggerDownload(bytes, `slide-${String(active + 1).padStart(2, '0')}.png`, 'image/png');
    setStatus(`Downloaded slide ${active + 1} (${spec.width} × ${spec.height} PNG).`);
  };

  const copyCaption = async () => {
    const text = slides
      .map((s) => [s.title, ...s.lines, s.quoteAuthor ? `— ${s.quoteAuthor}` : '', s.url].filter(Boolean).join('\n'))
      .join('\n\n');
    try {
      await navigator.clipboard.writeText(text);
      toast('Carousel text & caption copied');
    } catch {
      setStatus('Clipboard access is unavailable in this browser.');
    }
  };

  const saveDraft = async () => {
    if (saving || !slides.length) return;
    setSaving(true);
    try {
      const payload = {
        title: (title || slides[0]?.title || 'Untitled carousel').slice(0, 140),
        format,
        theme_id: activeTemplateId ? `tpl_${activeTemplateId}` : themeId,
        density,
        raw_text: rawText,
        brand_kit_id: activeKitId || null,
        slides: slides.map(({ imageDataUrl: _img, ...rest }) => rest),
        caption: slides.map((s) => s.title).filter(Boolean).join(' · '),
      };
      const res = savedId
        ? await api<{ carousel: SavedCarousel }>(`/api/studio/carousels/${savedId}`, 'PATCH', payload)
        : await api<{ carousel: SavedCarousel }>('/api/studio/carousels', 'POST', payload);
      setSavedId(res.carousel.id);
      await refreshLibrary();
      toast('Carousel saved to your account');
    } catch (err) {
      toast('Could not save: ' + messageOf(err));
    } finally {
      setSaving(false);
    }
  };

  const loadDraft = (c: SavedCarousel) => {
    setSavedId(c.id);
    setTitle(c.title);
    setFormat(c.format);
    const kit = kits.find((k) => k.id === c.brand_kit_id);
    const baseBrand = kit ? { ...DEFAULT_BRAND, ...kit.config } : { ...DEFAULT_BRAND };
    setActiveKitId(kit?.id ?? '');
    const tplId = (c.theme_id as string).startsWith('tpl_') ? (c.theme_id as string).slice(4) : '';
    const tpl = tplId ? savedTemplates.find((t) => t.id === tplId) : undefined;
    let lost = false;
    if (tpl) {
      setActiveTemplateId(tpl.id);
      setThemeId('reference');
      setBrand({ ...baseBrand, accent: '', background: '', reference: tpl.config });
    } else {
      setActiveTemplateId('');
      setBrand(baseBrand);
      lost = (c.theme_id === 'reference' && !kit?.config.reference) || (!!tplId && !tpl);
      setThemeId(lost ? 'editorial' : themeOf(c.theme_id, kit?.config).id);
    }
    setDensity(c.density);
    setRawText(c.raw_text);
    setManualOverride(c.slides.length > 0);
    setSlides(c.slides.length > 0 ? c.slides : autoPaginateText(c.raw_text, c.format, c.density, measurer));
    setActive(0);
    setStatus(lost ? `Loaded “${c.title}”. Its template was deleted, so it has another theme now.` : `Loaded “${c.title}”.`);
  };

  // A deck that was chosen under Artifacts, as soon as the library is here with its kits and templates.
  const askedDeck = useStore(studio, (s) => s.deck);
  useEffect(() => {
    const deck = askedDeck && savedList.find((c) => c.id === askedDeck);
    if (!deck) return;
    studio.set({ deck: '' });
    loadDraft(deck);
  }, [askedDeck, savedList]);

  /** Takes the style of a file as a theme, and saves it as an editable template. */
  const applyTemplate = async (t: Template) => {
    const reference = toReference(t.name, t.look);
    const nextFormat = formatFor(t.look) ?? format;
    const config: BrandKitConfig = { ...brand, accent: '', background: '', reference };
    setBrand(config);
    setThemeId('reference');
    setSavedId(null);
    setFormat(nextFormat);
    const content = contentOf(t.text);
    if (content) {
      setManualOverride(false);
      setRawText(content.slice(0, MOST_TEXT));
      setActive(0);
    }
    const missing = t.unread.length ? ` ${t.unread.length} pages could not be read.` : '';
    toast(content.length > MOST_TEXT ? `The text of ${t.name} is too long, so its end was left out.${missing}` : `Your slides have the style of ${t.name} now.${missing}`);
    const name = `Style of ${t.name}`.slice(0, 80);
    try {
      const res = await api<{ template: SavedTemplate }>('/api/studio/templates', 'POST', {
        name,
        source: t.name,
        format: nextFormat,
        config: reference,
      });
      setActiveTemplateId(res.template.id);
      setShowCustomize(true);
      await refreshLibrary();
    } catch (err) {
      toast('The template could not be saved: ' + messageOf(err));
    }
  };

  /** Selects a saved template and applies its colors, typography, and format. */
  const selectSavedTemplate = (tpl: SavedTemplate) => {
    setActiveTemplateId(tpl.id);
    setThemeId('reference');
    setFormat(tpl.format);
    setBrand((b) => ({ ...b, accent: '', background: '', reference: tpl.config }));
  };

  /** Updates the active saved template in place and automatically saves it after a brief debounce. */
  const updateActiveTemplate = (patch: Partial<Reference>, nextName?: string) => {
    const cur = savedTemplates.find((t) => t.id === activeTemplateId);
    if (!cur) return;
    const updatedName = (nextName ?? cur.name).slice(0, 80);
    const updatedConfig: Reference = { ...cur.config, ...patch, name: updatedName.slice(0, 60) };
    const updated: SavedTemplate = { ...cur, name: updatedName, format, config: updatedConfig };
    setSavedTemplates((prev) => prev.map((t) => (t.id === cur.id ? updated : t)));
    setBrand((b) => ({ ...b, accent: '', background: '', reference: updatedConfig }));
    setTemplateSaveStates((states) => ({ ...states, [cur.id]: 'saving' }));
    const pending = pendingTemplates.current.get(cur.id);
    if (pending) window.clearTimeout(pending.timer);
    const template = { ...updated, name: updatedName.trim() || pending?.template.name || cur.name };
    const timer = window.setTimeout(() => void flushTemplate(cur.id), 450);
    pendingTemplates.current.set(cur.id, { template, timer });
  };

  /** Saves the currently selected built-in theme as a new editable, auto-saving user template. */
  const saveCurrentAsTemplate = async () => {
    const name = `${theme.name} Custom`.slice(0, 80);
    const ref: Reference = {
      name: name.slice(0, 60),
      bg: brand.background || theme.bg,
      ink: theme.ink,
      accent: brand.accent || theme.accent,
      surface: theme.surface,
      headingFont: theme.headingFont,
      bodyFont: theme.bodyFont,
      paper: theme.motif === 'notebook' ? 'lined' : theme.motif === 'dot-grid' ? 'dots' : 'plain',
      frame: theme.motif === 'broadsheet' ? 'double' : 'none',
      spiral: false,
    };
    try {
      const res = await api<{ template: SavedTemplate }>('/api/studio/templates', 'POST', {
        name,
        source: theme.id,
        format,
        config: ref,
      });
      await refreshLibrary();
      selectSavedTemplate(res.template);
      setShowCustomize(true);
      toast(`Saved “${res.template.name}” as an editable template`);
    } catch (err) {
      toast('Could not save template: ' + messageOf(err));
    }
  };

  /** Asks the chat model to apply further style updates to the active saved template and auto-save it. */
  const refineActiveTemplate = async (e: FormEvent) => {
    e.preventDefault();
    if (!activeSavedTemplate || !tplPrompt.trim() || tplRefining) return;
    const id = activeSavedTemplate.id;
    setTplRefining(true);
    try {
      if (!await flushTemplate(id)) return;
      const res = await api<{ template: SavedTemplate }>(`/api/studio/templates/${id}/refine`, 'POST', {
        instruction: tplPrompt.trim(),
        model: aiModel || undefined,
      });
      setSavedTemplates((prev) => prev.map((t) => (t.id === id ? res.template : t)));
      if (activeTemplate.current === id) selectSavedTemplate(res.template);
      setTplPrompt('');
      setTemplateSaveStates((states) => ({ ...states, [id]: 'saved' }));
      toast(`Updated and saved “${res.template.name}”`);
    } catch (err) {
      toast('Could not update template: ' + messageOf(err));
    } finally {
      setTplRefining(false);
    }
  };

  const deleteSavedTemplate = async (id: string) => {
    try {
      await flushTemplate(id);
      await api(`/api/studio/templates/${id}`, 'DELETE');
      setSavedTemplates((prev) => prev.filter((t) => t.id !== id));
      if (activeTemplateId === id) {
        setActiveTemplateId('');
        setThemeId('editorial');
      }
      toast('Template deleted');
    } catch (err) {
      toast('Could not delete template: ' + messageOf(err));
    }
  };

  const deleteDraft = async (id: string) => {
    try {
      await api(`/api/studio/carousels/${id}`, 'DELETE');
      if (savedId === id) setSavedId(null);
      await refreshLibrary();
      toast('Draft deleted');
    } catch (err) {
      toast('Could not delete: ' + messageOf(err));
    }
  };

  const saveBrandKit = async () => {
    const active = kits.find((k) => k.id === activeKitId);
    const name = (active?.config.reference && active.name) || brand.author?.trim() || brand.handle?.trim() || 'My Brand Kit';
    try {
      if (activeKitId) {
        await api(`/api/studio/brand-kits/${activeKitId}`, 'PATCH', { name, is_default: true, config: brand });
      } else {
        const res = await api<{ brand_kit: BrandKit }>('/api/studio/brand-kits', 'POST', {
          name,
          is_default: true,
          config: brand,
        });
        setActiveKitId(res.brand_kit.id);
      }
      await refreshLibrary();
      toast('Brand kit saved');
    } catch (err) {
      toast('Could not save brand kit: ' + messageOf(err));
    }
  };

  return (
    <div className="studio-layout">
      {/* TOP SINGLE ROW: Format, Visual Themes, Brand Kit & Saved Drafts */}
      <section className="studio-bar" aria-label="Themes and styling">
        <div className="studio-bar-row">
          <div className="studio-bar-group studio-bar-formats">
            <span className="studio-bar-label">Format</span>
            <div className="studio-formats" role="group" aria-label="Aspect ratio">
              {FORMAT_LIST.map((f) => (
                <button
                  key={f.id}
                  type="button"
                  aria-pressed={format === f.id}
                  className={'studio-format-btn' + (format === f.id ? ' active' : '')}
                  title={f.platforms}
                  onClick={() => setFormat(f.id)}
                >
                  <b>{f.ratio}</b>
                  <small>{f.label}</small>
                </button>
              ))}
            </div>
          </div>

          <div className="studio-bar-divider" aria-hidden="true" />

          <div className="studio-bar-group studio-bar-themes">
            <span className="studio-bar-label">Themes ({savedTemplates.length + themes.length})</span>
            <div className="studio-themes" role="radiogroup" aria-label="Carousel themes">
              {savedTemplates.map((tpl) => {
                const specT = themeFromReference(tpl.config);
                const selected = activeTemplateId === tpl.id;
                return (
                  <button
                    key={tpl.id}
                    type="button"
                    role="radio"
                    aria-checked={selected}
                    tabIndex={selected ? 0 : -1}
                    onKeyDown={selectWithKeys}
                    title={`${tpl.name} — Saved template`}
                    className={'studio-theme-card' + (selected ? ' active' : '')}
                    onClick={() => selectSavedTemplate(tpl)}
                  >
                    <span
                      className="studio-swatch"
                      style={{ background: specT.bg, borderColor: specT.border }}
                    >
                      <span className="studio-swatch-bar" style={{ background: specT.accent }} />
                      <span className="studio-swatch-ink" style={{ color: specT.ink }}>Aa</span>
                    </span>
                    <span className="studio-theme-meta">
                      <b>{tpl.name}</b>
                      <small>Saved template</small>
                    </span>
                  </button>
                );
              })}
              {themes.map((t) => {
                const selected = !activeTemplateId && themeId === t.id;
                return (
                  <button
                    key={t.id}
                    type="button"
                    role="radio"
                    aria-checked={selected}
                    tabIndex={selected ? 0 : -1}
                    onKeyDown={selectWithKeys}
                    title={`${t.name} — ${t.tagline}`}
                    className={'studio-theme-card' + (selected ? ' active' : '')}
                    onClick={() => {
                      setActiveTemplateId('');
                      setThemeId(t.id);
                      setBrand((b) => ({ ...b, accent: '', background: '' }));
                    }}
                  >
                    <span
                      className="studio-swatch"
                      style={{
                        background: t.mesh ? `linear-gradient(135deg, ${t.mesh[0]}, ${t.mesh[1]}, ${t.mesh[2]})` : t.bg,
                        borderColor: t.border,
                      }}
                    >
                      <span className="studio-swatch-bar" style={{ background: t.accent }} />
                      <span className="studio-swatch-ink" style={{ color: t.ink }}>Aa</span>
                    </span>
                    <span className="studio-theme-meta">
                      <b>{t.name}</b>
                      <small>{t.tagline}</small>
                    </span>
                  </button>
                );
              })}
            </div>
          </div>

          <div className="studio-bar-divider" aria-hidden="true" />

          <div className="studio-bar-actions">
            <button
              type="button"
              className={'btn sm' + (showCustomize ? ' primary' : '')}
              aria-expanded={showCustomize}
              onClick={() => {
                setShowCustomize((v) => !v);
                setShowTemplate(false);
                setShowBrand(false);
                setShowSaved(false);
              }}
            >
              {activeSavedTemplate ? 'Edit template' : 'Customize'}
              <Icon name="chevron" size="xs" />
            </button>
            <button
              type="button"
              className={'btn sm' + (showTemplate ? ' primary' : '')}
              aria-expanded={showTemplate}
              onClick={() => {
                setShowTemplate((v) => !v);
                setShowCustomize(false);
              }}
            >
              Template from file
              <Icon name="chevron" size="xs" />
            </button>
            <button
              type="button"
              className={'btn sm' + (showBrand ? ' primary' : '')}
              aria-expanded={showBrand}
              onClick={() => {
                setShowBrand((v) => !v);
                setShowSaved(false);
              }}
            >
              Brand Kit
              <Icon name="chevron" size="xs" />
            </button>
            {savedList.length > 0 && (
              <button
                type="button"
                className={'btn sm' + (showSaved ? ' primary' : '')}
                aria-expanded={showSaved}
                onClick={() => {
                  setShowSaved((v) => !v);
                  setShowBrand(false);
                }}
              >
                Saved Drafts ({savedList.length})
                <Icon name="chevron" size="xs" />
              </button>
            )}
          </div>
        </div>

        {showCustomize && (
          <div className="studio-brand-box">
            {activeSavedTemplate ? (
              <>
                <fieldset className="studio-brand-row" disabled={tplRefining} style={{ border: 0, padding: 0, margin: 0, minWidth: 0 }}>
                  <input
                    className="input sm-select"
                    aria-label="Template name"
                    value={activeSavedTemplate.name}
                    onChange={(e) => updateActiveTemplate({}, e.target.value)}
                  />
                  <label className="small muted row" style={{ alignItems: 'center' }}>
                    Bg
                    <input
                      type="color"
                      aria-label="Template background color"
                      value={activeSavedTemplate.config.bg}
                      onChange={(e) => updateActiveTemplate({ bg: e.target.value })}
                    />
                  </label>
                  <label className="small muted row" style={{ alignItems: 'center' }}>
                    Text
                    <input
                      type="color"
                      aria-label="Template text color"
                      value={activeSavedTemplate.config.ink}
                      onChange={(e) => updateActiveTemplate({ ink: e.target.value })}
                    />
                  </label>
                  <label className="small muted row" style={{ alignItems: 'center' }}>
                    Accent
                    <input
                      type="color"
                      aria-label="Template accent color"
                      value={activeSavedTemplate.config.accent}
                      onChange={(e) => updateActiveTemplate({ accent: e.target.value })}
                    />
                  </label>
                  <select
                    className="input sm-select"
                    aria-label="Template paper"
                    value={activeSavedTemplate.config.paper}
                    onChange={(e) => updateActiveTemplate({ paper: e.target.value as Reference['paper'] })}
                  >
                    <option value="plain">Plain paper</option>
                    <option value="lined">Lined paper</option>
                    <option value="grid">Grid paper</option>
                    <option value="dots">Dotted paper</option>
                  </select>
                  <select
                    className="input sm-select"
                    aria-label="Template frame"
                    value={activeSavedTemplate.config.frame}
                    onChange={(e) => updateActiveTemplate({ frame: e.target.value as Reference['frame'] })}
                  >
                    <option value="none">No frame</option>
                    <option value="single">Single frame</option>
                    <option value="double">Double frame</option>
                  </select>
                  <label className="row small" style={{ alignItems: 'center', cursor: 'pointer', whiteSpace: 'nowrap' }}>
                    <input
                      type="checkbox"
                      checked={!!activeSavedTemplate.config.spiral}
                      onChange={(e) => updateActiveTemplate({ spiral: e.target.checked })}
                    />
                    Spiral
                  </label>
                  <span className="small muted" role="status">
                    {({ saving: 'Saving…', saved: 'Saved automatically', error: 'Changes could not be saved', idle: 'Auto-saves on change' })[templateSaveStates[activeSavedTemplate.id] ?? 'idle']}
                  </span>
                  <button type="button" className="btn sm" onClick={() => void deleteSavedTemplate(activeSavedTemplate.id)}>Delete</button>
                </fieldset>
                <form className="studio-brand-row" style={{ marginTop: 8 }} onSubmit={(e) => void refineActiveTemplate(e)}>
                  <input
                    className="input grow"
                    aria-label="Ask for further template updates"
                    placeholder="Ask for further updates (e.g. warmer background, serif headings, double frame)…"
                    value={tplPrompt}
                    disabled={tplRefining}
                    onChange={(e) => setTplPrompt(e.target.value)}
                  />
                  <button type="submit" className="btn sm primary" disabled={tplRefining || !tplPrompt.trim()}>
                    {tplRefining ? 'Updating…' : 'Update & Save'}
                  </button>
                </form>
              </>
            ) : (
              <div className="studio-brand-row">
                <span className="small muted">Save “{theme.name}” as your own template to customize colors, paper, frames, or ask AI for further updates with automatic saving.</span>
                <button type="button" className="btn sm primary" onClick={() => void saveCurrentAsTemplate()}>
                  Save as editable template
                </button>
              </div>
            )}
          </div>
        )}

        {showTemplate && <TemplateBox model={aiModel} done={(t) => { setShowTemplate(false); void applyTemplate(t); }} />}

        {showBrand && (
          <div className="studio-brand-box">
            <div className="studio-brand-row">
              {kits.length > 0 && (
                <select
                  className="input sm-select"
                  aria-label="Saved brand kit"
                  value={activeKitId}
                  onChange={(e) => {
                    const k = kits.find((x) => x.id === e.target.value);
                    setActiveKitId(e.target.value);
                    if (k) setBrand({ ...DEFAULT_BRAND, ...k.config });
                    if (k?.config.reference) setThemeId('reference');
                    else if (k && themeId === 'reference') setThemeId('editorial');
                  }}
                >
                  <option value="">Custom</option>
                  {kits.map((k) => <option key={k.id} value={k.id}>{k.name}</option>)}
                </select>
              )}
              <input
                className="input sm-select"
                placeholder="Author name"
                aria-label="Author name"
                value={brand.author ?? ''}
                onChange={(e) => setBrand((b) => ({ ...b, author: e.target.value }))}
              />
              <input
                className="input sm-select"
                placeholder="@handle"
                aria-label="Social handle"
                value={brand.handle ?? ''}
                onChange={(e) => setBrand((b) => ({ ...b, handle: e.target.value }))}
              />
              <label className="small muted row" style={{ alignItems: 'center' }}>
                Accent
                <input
                  type="color"
                  value={brand.accent || theme.accent}
                  onChange={(e) => setBrand((b) => ({ ...b, accent: e.target.value }))}
                />
              </label>
              <label className="small muted row" style={{ alignItems: 'center' }}>
                Bg
                <input
                  type="color"
                  value={brand.background || theme.bg}
                  onChange={(e) => setBrand((b) => ({ ...b, background: e.target.value }))}
                />
              </label>
              <select
                className="input sm-select"
                aria-label="Slide counter style"
                value={brand.counterStyle ?? 'fraction'}
                onChange={(e) => setBrand((b) => ({ ...b, counterStyle: e.target.value as CounterStyle }))}
              >
                <option value="fraction">01 / 05</option>
                <option value="dots">Dots</option>
                <option value="bar">Progress bar</option>
                <option value="none">No counter</option>
              </select>
              <label className="row small" style={{ alignItems: 'center', cursor: 'pointer', whiteSpace: 'nowrap' }}>
                <input
                  type="checkbox"
                  checked={brand.showSwipe !== false}
                  onChange={(e) => setBrand((b) => ({ ...b, showSwipe: e.target.checked }))}
                />
                “Swipe →”
              </label>
              <label className="row small" style={{ alignItems: 'center', cursor: 'pointer', whiteSpace: 'nowrap' }}>
                <input
                  type="checkbox"
                  checked={!!brand.seamlessBridge}
                  onChange={(e) => setBrand((b) => ({ ...b, seamlessBridge: e.target.checked }))}
                />
                Wave
              </label>
              <button type="button" className="btn sm primary" onClick={() => void saveBrandKit()}>Save Kit</button>
            </div>
          </div>
        )}

        {showSaved && savedList.length > 0 && (
          <div className="studio-saved-box">
            <ul className="studio-saved-list">
              {savedList.map((c) => (
                <li key={c.id} className={'studio-saved-item' + (savedId === c.id ? ' active' : '')}>
                  <button type="button" className="grow" onClick={() => loadDraft(c)}>
                    <b>{c.title}</b>
                    <small className="muted">{c.slides.length} slides · {c.format}</small>
                  </button>
                  <button type="button" className="icon-btn" aria-label={`Delete ${c.title}`} onClick={() => void deleteDraft(c.id)}>
                    ✕
                  </button>
                </li>
              ))}
            </ul>
          </div>
        )}
      </section>

      <div className="studio-grid">
        {/* LEFT PANE: Big Textbox, Recipes, AI Assist, Active Slide Editor */}
        <section className="studio-pane" aria-label="Content and slides">
        <div className="studio-pane-head">
          <h2>Paste Content</h2>
          <span className="muted small">{rawText.length.toLocaleString()} / 32,768</span>
        </div>

        <div className="studio-recipes" aria-label="Quick recipes">
          {RECIPES.map((r) => (
            <button key={r.id} type="button" className="chip" onClick={() => applyRecipe(r.id)}>
              {r.name}
            </button>
          ))}
        </div>

        <label className="field">
          <span className="small muted">Paste notes, an article, bullets, quotes, or code — fits automatically into multiple images</span>
          <textarea
            className="input studio-bigbox"
            aria-label="Carousel content"
            rows={10}
            maxLength={32768}
            value={rawText}
            onChange={(e) => {
              setManualOverride(false);
              setRawText(e.target.value);
            }}
            placeholder="Paste your article, LinkedIn post, checklist, or notes here. Use # headings or --- for explicit breaks, or just paste plain paragraphs!"
          />
        </label>

        <div className="row studio-controls">
          <label className="field grow">
            <span className="small muted">Text density</span>
            <select
              className="input sm-select"
              aria-label="Text density"
              value={density}
              onChange={(e) => {
                setManualOverride(false);
                setDensity(e.target.value as Density);
              }}
            >
              <option value="airy">Airy (larger text, more slides)</option>
              <option value="balanced">Balanced</option>
              <option value="compact">Compact (fewer slides)</option>
            </select>
          </label>
          {manualOverride && (
            <button
              type="button"
              className="btn sm"
              style={{ alignSelf: 'end' }}
              onClick={() => setManualOverride(false)}
              title="Re-flow slides automatically from the big textbox"
            >
              Re-fit from text
            </button>
          )}
        </div>

        <div className="studio-ai-box">
          <button
            type="button"
            className="studio-accordion"
            aria-expanded={showAi}
            onClick={() => setShowAi((v) => !v)}
          >
            <Icon name="spark" size="sm" />
            <span className="grow">AI Restructure &amp; Trends (optional)</span>
            <Icon name="chevron" size="xs" />
          </button>
          {showAi && (
            <form className="studio-ai-form" onSubmit={runAiDraft}>
              <div className="row">
                <label className="field grow">
                  <span className="small">Source</span>
                  <select className="input sm-select" value={aiSource} onChange={(e) => setAiSource(e.target.value as 'brief' | 'news' | 'x')}>
                    <option value="brief">Polish pasted text</option>
                    <option value="news">Google Trends</option>
                    <option value="x">X Trends</option>
                  </select>
                </label>
                <label className="field">
                  <span className="small">Slides</span>
                  <select className="input sm-select" aria-label="AI slide count" value={aiCount} onChange={(e) => setAiCount(Number(e.target.value))}>
                    {[3, 4, 5, 6, 7, 8, 10, 12, 15].map((n) => (
                      <option key={n} value={n}>{n}</option>
                    ))}
                  </select>
                </label>
              </div>
              {aiSource === 'brief' && (
                <div className="row">
                  <label className="field grow">
                    <span className="small">Tone</span>
                    <select className="input sm-select" value={aiTone} onChange={(e) => setAiTone(e.target.value as (typeof TONES)[number])}>
                      {TONES.map((t) => <option key={t} value={t}>{t[0]!.toUpperCase() + t.slice(1)}</option>)}
                    </select>
                  </label>
                  <label className="field grow">
                    <span className="small">Model</span>
                    <select className="input sm-select" value={aiModel} onChange={(e) => setAiModel(e.target.value)}>
                      <option value="">Default model</option>
                      {(models?.models ?? []).map((m) => <option key={m} value={m}>{m}</option>)}
                    </select>
                  </label>
                </div>
              )}
              <div className="row">
                <button type="submit" className="btn sm primary grow" disabled={aiBusy}>
                  {aiBusy ? 'Drafting…' : aiSource === 'brief' ? 'Restructure with AI' : 'Fetch Trends'}
                </button>
                {aiBusy && (
                  <button type="button" className="btn sm" onClick={() => abortRef.current?.abort()}>
                    Stop
                  </button>
                )}
              </div>
            </form>
          )}
        </div>

        {/* Active slide fine-tune editor */}
        {currentSlide && (
          <div className="studio-slide-edit">
            <div className="studio-pane-head">
              <h3>Edit Slide {active + 1} of {slides.length}</h3>
              <div className="row">
                <button type="button" className="btn sm" onClick={() => moveSlide(-1)} disabled={active === 0} title="Move left" aria-label="Move slide left">←</button>
                <button type="button" className="btn sm" onClick={() => moveSlide(1)} disabled={active >= slides.length - 1} title="Move right" aria-label="Move slide right">→</button>
                <button type="button" className="btn sm" onClick={addSlide} disabled={slides.length >= MOST_SLIDES} title="Add slide" aria-label="Add slide">+</button>
                <button type="button" className="btn sm danger" onClick={removeSlide} disabled={slides.length <= 1} title="Remove slide" aria-label="Remove slide">✕</button>
              </div>
            </div>

            <label className="field">
              <span className="small">Slide layout</span>
              <select
                className="input sm-select"
                aria-label="Slide layout"
                value={currentSlide.layout}
                onChange={(e) => updateSlide({ layout: e.target.value as LayoutId })}
              >
                {(Object.keys(LAYOUT_LABELS) as LayoutId[]).map((id) => (
                  <option key={id} value={id}>{LAYOUT_LABELS[id]}</option>
                ))}
              </select>
            </label>

            {currentSlide.layout === 'big_stat' && (
              <label className="field">
                <span className="small">Hero metric</span>
                <input className="input sm-select" value={currentSlide.stat ?? ''} onChange={(e) => updateSlide({ stat: e.target.value })} placeholder="e.g. 87% or 10×" />
              </label>
            )}

            <label className="field">
              <span className="small">Slide title</span>
              <input
                className="input sm-select"
                aria-label="Slide title"
                value={currentSlide.title}
                onChange={(e) => updateSlide({ title: e.target.value })}
              />
            </label>

            {currentSlide.layout !== 'comparison_split' && currentSlide.layout !== 'quote_callout' && (
              <label className="field">
                <span className="small">Slide body</span>
                <textarea
                  className="input studio-slide-body"
                  aria-label="Slide body"
                  rows={4}
                  value={currentSlide.lines.join('\n')}
                  onChange={(e) => updateSlide({ lines: e.target.value.split('\n') })}
                />
              </label>
            )}

            {currentSlide.layout === 'comparison_split' && (
              <div className="pair">
                <div className="stack-sm">
                  <label className="field">
                    <span className="small">Left heading</span>
                    <input
                      className="input sm-select"
                      aria-label="Left column heading"
                      value={currentSlide.leftTitle ?? ''}
                      onChange={(e) => updateSlide({ leftTitle: e.target.value })}
                      placeholder="Before"
                    />
                  </label>
                  <label className="field">
                    <span className="small">Left points</span>
                    <textarea
                      className="input studio-slide-body"
                      aria-label="Left column points"
                      rows={4}
                      value={(currentSlide.leftLines ?? []).join('\n')}
                      onChange={(e) => updateSlide({ leftLines: e.target.value.split('\n') })}
                    />
                  </label>
                </div>
                <div className="stack-sm">
                  <label className="field">
                    <span className="small">Right heading</span>
                    <input
                      className="input sm-select"
                      aria-label="Right column heading"
                      value={currentSlide.rightTitle ?? ''}
                      onChange={(e) => updateSlide({ rightTitle: e.target.value })}
                      placeholder="After"
                    />
                  </label>
                  <label className="field">
                    <span className="small">Right points</span>
                    <textarea
                      className="input studio-slide-body"
                      aria-label="Right column points"
                      rows={4}
                      value={(currentSlide.rightLines ?? []).join('\n')}
                      onChange={(e) => updateSlide({ rightLines: e.target.value.split('\n') })}
                    />
                  </label>
                </div>
              </div>
            )}

            {currentSlide.layout === 'quote_callout' && (
              <label className="field">
                <span className="small">Attribution</span>
                <input className="input sm-select" value={currentSlide.quoteAuthor ?? ''} onChange={(e) => updateSlide({ quoteAuthor: e.target.value })} placeholder="Author or source" />
              </label>
            )}

            <div className="row" style={{ alignItems: 'center' }}>
              <button type="button" className="btn sm" onClick={() => photoInputRef.current?.click()}>
                <Icon name="image" size="sm" />
                <span>Slide photo</span>
              </button>
              <input ref={photoInputRef} type="file" accept="image/*" hidden aria-label="Slide photo" onChange={onPhotoUpload} />
              {currentSlide.imageDataUrl && (
                <button type="button" className="btn sm danger" onClick={() => updateSlide({ imageDataUrl: undefined })}>
                  Remove photo
                </button>
              )}
            </div>
          </div>
        )}
      </section>

      {/* CENTER STAGE: Live Canvas Preview & Multi-Slide Filmstrip */}
      <section className="studio-stage" aria-label="Slide preview">
        <div className="studio-stage-bar">
          <div>
            <strong>{slides.length} {slides.length === 1 ? 'Slide' : 'Slides'}</strong>
            <span className="muted small"> · {spec.label} ({spec.ratio} · {spec.width}×{spec.height}) · for {spec.platforms}</span>
          </div>
          <span className={`small ${fits ? 'muted' : 'error'}`} role="status">
            {fits ? status : 'This slide has extra text — switch density to Compact or split it.'}
          </span>
        </div>

        {/* Multi-slide Filmstrip */}
        <div className="studio-strip" role="tablist" aria-label="Slides">
          {slides.map((s, i) => (
            <button
              key={s.id}
              type="button"
              role="tab"
              id={`${slidePreview}-${i}`}
              aria-controls={slidePreview}
              aria-selected={i === active}
              aria-label={`Slide ${i + 1}`}
              tabIndex={i === active ? 0 : -1}
              onKeyDown={selectWithKeys}
              className={'studio-thumb' + (i === active ? ' active' : '')}
              onClick={() => setActive(i)}
            >
              <span className="studio-thumb-num">{String(i + 1).padStart(2, '0')}</span>
              <span className="studio-thumb-title">{s.title || s.lines[0] || 'Untitled'}</span>
              <span className="studio-thumb-layout">{LAYOUT_LABELS[s.layout]}</span>
            </button>
          ))}
        </div>

        <div className="studio-canvas-wrap" role="tabpanel" id={slidePreview} aria-labelledby={`${slidePreview}-${active}`} tabIndex={0}>
          <canvas
            ref={canvasRef}
            className="studio-canvas"
            width={spec.width}
            height={spec.height}
            aria-label="Carousel slide preview"
          />
        </div>

        {/* Export & Save Toolbar */}
        <div className="studio-export-bar">
          <button type="button" className="btn primary" disabled={!slides.length || exporting} onClick={() => void downloadZip()}>
            <Icon name="download" size="sm" /> Download All (.zip)
          </button>
          <button type="button" className="btn" disabled={!slides.length || exporting} onClick={() => void downloadPdf()}>
            LinkedIn PDF
          </button>
          <button type="button" className="btn" disabled={!slides.length} onClick={downloadCurrentPng}>
            Slide {active + 1} PNG
          </button>
          <button type="button" className="btn" disabled={!slides.length} onClick={() => void copyCaption()}>
            Copy Caption
          </button>
          <button type="button" className="btn" disabled={saving || !slides.length} onClick={() => void saveDraft()}>
            {saving ? 'Saving…' : savedId ? 'Update Draft' : 'Save Draft'}
          </button>
        </div>
      </section>
      </div>
    </div>
  );
}
