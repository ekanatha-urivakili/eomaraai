import { useCallback, useEffect, useId, useMemo, useRef, useState, type FormEvent } from 'react';
import { api, asMe, checkFetchError, currentUserHeader, messageOf } from '../../api/client';
import { readAsDataURL } from '../../lib/util';
import { MenuButton } from '../../shell/Dialogs';
import { Icon } from '../../shell/Icon';
import { app, ask, setPrefs, toast } from '../../state/app';
import { useStore } from '../../state/store';
import { studio } from '../../state/studio';
import { BrandPanel } from './BrandPanel';
import { DesignPanel } from './DesignPanel';
import { SlideEditor } from './SlideEditor';
import { type Template } from './TemplateBox';
import { loadImage, selectWithKeys, Thumb, usePhoto } from './Thumb';
import { MOST_TEXT, WritePanel, type Order } from './WritePanel';
import { buildSlidesPdf, buildZip, dataUrlToBytes, triggerDownload } from './engine/exporter';
import { renderSlide } from './engine/layouts';
import { fileName, firstTheme, postText, removedThemes, shownThemes, titlesOf } from './engine/library';
import { autoPaginateText, createCanvasMeasurer } from './engine/paginator';
import { contentOf, formatFor, themeFromReference, themeOf, toReference } from './engine/reference';
import { FORMAT_LIST, FORMATS, LAYOUT_LABELS, RECIPES } from './engine/themes';
import type { BrandKit, BrandKitConfig, Density, FormatId, Reference, SavedCarousel, SavedTemplate, Slide, ThemeId, ThemeSpec } from './engine/types';

const DEFAULT_BRAND: BrandKitConfig = {
  author: '', handle: '', tagline: '', accent: '', background: '', counterStyle: 'fraction', showSwipe: true, seamlessBridge: false,
};
/** As many slides as a post on the networks can have, and as the engine keeps. */
const MOST_SLIDES = 20;
/** Three bytes for each character still fit into what the engine keeps. */
const MOST_CAPTION = 2700;
const TABS = [['write', 'Write'], ['design', 'Design'], ['brand', 'Brand'], ['drafts', 'Drafts']] as const;
type PanelTab = (typeof TABS)[number][0];
const many = (n: number, what: string) => `${n} ${what}${n === 1 ? '' : 's'}`;

export function CarouselStudio() {
  const ids = useId();
  const user = useStore(app, (s) => s.user);
  const hidden = useStore(app, (s) => s.prefs.hidden_themes);
  const removed = useMemo(() => removedThemes(hidden), [hidden]);

  // What is on the slides
  const [slides, setSlides] = useState<Slide[]>(() => autoPaginateText(RECIPES[0]!.sample, 'portrait', 'balanced'));
  const [active, setActive] = useState(0);
  const [title, setTitle] = useState('');
  const [named, setNamed] = useState(false); // a title that the person typed stays
  const [caption, setCaption] = useState<string | null>(null); // null: the words of the slides
  const [label, setLabel] = useState('');
  // How they look
  const [format, setFormat] = useState<FormatId>('portrait');
  const [themeId, setThemeId] = useState<ThemeId>(() => firstTheme(removed));
  const [density, setDensity] = useState<Density>('balanced');
  const [brand, setBrand] = useState<BrandKitConfig>(() => ({ ...DEFAULT_BRAND, author: user?.email?.split('@')[0] || '' }));
  // Where they come from
  const [way, setWay] = useState<'model' | 'text'>('model');
  const [text, setText] = useState(RECIPES[0]!.sample);
  const [follows, setFollows] = useState(true); // the slides are made from the text, again at each change of it
  const [order, setOrder] = useState<Order>({ source: 'brief', brief: '', count: 5, tone: 'educational', model: '' });
  const written = useRef<string | null>(null); // the notes that a model wrote these slides from
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  // What would be lost: edited is work by hand, unsaved is everything that no draft holds
  const [edited, setEdited] = useState(false);
  const [unsaved, setUnsaved] = useState(false);
  const changes = useRef(0);
  const handEdits = useRef(0);
  const deck = useRef(0); // another carousel is open since then

  const [savedId, setSavedId] = useState<string | null>(null);
  const [drafts, setDrafts] = useState<SavedCarousel[]>([]);
  const [kits, setKits] = useState<BrandKit[]>([]);
  const [activeKitId, setActiveKitId] = useState('');
  const [savedTemplates, setSavedTemplates] = useState<SavedTemplate[]>([]);
  const [activeTemplateId, setActiveTemplateId] = useState('');
  const [templateSaveStates, setTemplateSaveStates] = useState<Record<string, 'saving' | 'saved' | 'error'>>({});
  const [refining, setRefining] = useState(false);
  const [saving, setSaving] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [status, setStatus] = useState('');
  const [fits, setFits] = useState(true);

  const fromChat = useStore(studio, (s) => s.file);
  const [panel, setPanel] = useState<PanelTab>(fromChat ? 'design' : 'write');
  useEffect(() => { if (fromChat) setPanel('design'); }, [fromChat]);

  const canvasRef = useRef<HTMLCanvasElement>(null);
  const stage = useRef<HTMLElement>(null);
  const abortRef = useRef<AbortController | null>(null);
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
  const template = savedTemplates.find((t) => t.id === activeTemplateId) ?? null;
  const theme = template ? themeFromReference(template.config) : themeOf(themeId, brand);
  const kitReference = kits.find((k) => k.id === activeKitId)?.config.reference;
  const own = !template && themeId === 'reference' ? brand.reference : kitReference;
  const bgImage = usePhoto(currentSlide?.imageDataUrl);
  const measurer = useMemo(() => createCanvasMeasurer(theme.bodyFont), [theme.bodyFont]);
  const post = caption ?? postText(slides);

  const changed = () => { changes.current++; setUnsaved(true); };
  const editedByHand = () => { changed(); handEdits.current++; setEdited(true); };
  /** Runs at once, or after a question when work of the person would be lost. */
  const guarded = (lost: boolean, text: string, run: () => void) => {
    if (lost) ask({ title: 'Replace these slides?', text, ok: 'Replace', danger: true, run });
    else run();
  };
  const EDITS = 'You changed them by hand, and those changes are lost.';
  /** Another carousel begins: what still runs for the one before does not reach it. */
  const begin = (next: Slide[], keepsText: boolean) => {
    abortRef.current?.abort();
    deck.current++;
    setSlides(next);
    setActive(0);
    setLabel('');
    setCaption(null);
    setNamed(false);
    setEdited(false);
    setError('');
    setStatus('');
    setFollows(keepsText);
    if (keepsText) written.current = null;
  };

  const refreshLibrary = useCallback(async () => {
    try {
      const [cRes, kRes, tRes] = await Promise.all([
        api<{ carousels: SavedCarousel[] }>('/api/studio/carousels'),
        api<{ brand_kits: BrandKit[] }>('/api/studio/brand-kits'),
        api<{ templates: SavedTemplate[] }>('/api/studio/templates'),
      ]);
      setDrafts(cRes.carousels ?? []);
      const list = kRes.brand_kits ?? [];
      setKits(list);
      const tList = tRes.templates ?? [];
      setSavedTemplates((previous) => tList.map((item) =>
        pendingTemplates.current.has(item.id) || savingTemplates.current.has(item.id)
          ? previous.find((local) => local.id === item.id) ?? item
          : item));
      if (kitInitializedRef.current) return;
      kitInitializedRef.current = true;
      const def = list.find((k) => k.is_default);
      if (def) {
        setActiveKitId(def.id);
        setBrand((b) => ({ ...DEFAULT_BRAND, ...b, ...def.config }));
      }
      const wanted = new URLSearchParams(window.location.search).get('template');
      const found = wanted && tList.find((t) => t.id === wanted);
      if (found) { chooseTemplate(found); setPanel('design'); }
    } catch (err) {
      setStatus('Your drafts and templates could not be loaded: ' + messageOf(err));
    }
  }, []);
  useEffect(() => { void refreshLibrary(); }, [refreshLibrary]);

  // The slides follow the text until a model writes them or a hand changes them.
  useEffect(() => {
    if (!follows) return;
    const all = autoPaginateText(text, format, density, measurer, 400);
    const next = all.slice(0, MOST_SLIDES);
    setSlides(next);
    setActive((prev) => Math.min(prev, Math.max(0, next.length - 1)));
    if (!named) setTitle((next[0]?.title ?? '').slice(0, 100));
    setStatus(!next.length ? ''
      : all.length > next.length ? `The text is long enough for ${all.length} slides. A post holds ${MOST_SLIDES}, so the rest was left out.`
        : `${many(next.length, 'slide')} from ${RECIPES.some((r) => r.sample === text) ? 'an example' : 'your text'}.`);
  }, [text, format, density, measurer, follows, named]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !currentSlide) return;
    setFits(renderSlide(canvas, { slide: currentSlide, index: active, total: slides.length, format, themeId, density, brand, label, bgImage }).fits);
  }, [currentSlide, active, slides.length, format, themeId, density, brand, label, bgImage]);

  // ---- Slides by hand ----

  const byHand = (next: Slide[], at: number) => { editedByHand(); setFollows(false); setSlides(next); setActive(at); };
  const updateSlide = (patch: Partial<Slide>) => byHand(slides.map((s, i) => (i === active ? { ...s, ...patch } : s)), active);
  const addSlide = () => {
    const next = [...slides];
    next.splice(active + 1, 0, { id: `slide-${Date.now()}`, layout: 'standard_body', title: `Slide ${slides.length + 1}`, lines: ['Add your key point here.'] });
    byHand(next, active + 1);
  };
  const removeSlide = () => { if (slides.length > 1) byHand(slides.filter((_, i) => i !== active), Math.max(0, active - 1)); };
  const moveSlide = (by: -1 | 1) => {
    const to = active + by;
    if (to < 0 || to >= slides.length) return;
    const next = [...slides];
    next.splice(to, 0, ...next.splice(active, 1));
    byHand(next, to);
  };
  const addPhoto = async (file: File) => {
    const id = currentSlide?.id;
    const open = deck.current;
    const imageDataUrl = await readAsDataURL(file).catch(() => '');
    if (deck.current !== open) return;
    if (!imageDataUrl || !await loadImage(imageDataUrl)) { toast(`${file.name} could not be read as a picture.`); return; }
    if (deck.current !== open) return;
    editedByHand();
    setFollows(false);
    setSlides((prev) => prev.map((s) => (s.id === id ? { ...s, imageDataUrl } : s)));
    if (!activeTemplate.current) setThemeId('photo-backdrop');
  };

  // ---- Words ----

  const changeText = (next: string) => { setText(next); if (follows) changed(); };
  const refit = () => guarded(edited, EDITS, () => { begin(slides, true); changed(); });
  const applyRecipe = (id: string) => {
    const r = RECIPES.find((x) => x.id === id);
    if (!r) return;
    guarded(edited || (unsaved && text.trim() !== ''), 'The example takes the place of your text and slides.', () => {
      begin(slides, true);
      setSavedId(null);
      setUnsaved(false);
      setText(r.sample);
      setFormat(r.format);
      if (!activeTemplate.current && themeId !== 'reference') setThemeId(removed.includes(r.theme) ? firstTheme(removed) : r.theme);
    });
  };
  const startNew = () => {
    const run = () => {
      begin([], true);
      setSavedId(null);
      setUnsaved(false);
      setText('');
      setOrder((o) => ({ ...o, brief: '' }));
      setPanel('write');
    };
    if (unsaved) ask({ title: 'Start a new carousel?', text: 'This one has changes that are not saved in a draft.', ok: 'Start new', danger: true, run });
    else run();
  };

  const generate = (e: FormEvent) => {
    e.preventDefault();
    if (!busy) guarded(edited, EDITS, () => void write());
  };
  const write = async () => {
    const controller = new AbortController();
    abortRef.current = controller;
    const { source, brief, model, count, tone } = order;
    const before = handEdits.current;
    const open = deck.current;
    setBusy(true);
    setError('');
    setStatus(source === 'brief' ? 'The model writes your slides…' : 'Getting the trends…');
    try {
      const who = currentUserHeader();
      const resp = await fetch('/api/carousel', {
        method: 'POST',
        headers: { ...asMe(), 'Content-Type': 'application/json' },
        credentials: 'same-origin',
        signal: controller.signal,
        body: JSON.stringify({ source, brief: source === 'brief' ? brief : '', model, count, tone }),
      });
      await checkFetchError(resp, who);
      const data = (await resp.json().catch(() => ({}))) as { slides?: { title: string; lines: string[]; url?: string }[]; label?: string; error?: string };
      if (controller.signal.aborted) return;
      if (!data.slides?.length) throw new Error(data.error || 'No slides came back. Try again.');
      const made = data.slides.map((s, i, all): Slide => ({
        id: `ai-${i + 1}`,
        layout: i === 0 ? 'cover_hook' : i === all.length - 1 ? 'cta_closing' : 'standard_body',
        title: s.title, lines: s.lines, url: s.url,
      }));
      const show = () => {
        abortRef.current = null;
        begin(made, false);
        written.current = source === 'brief' ? brief : '';
        setSavedId(null);
        setLabel(data.label || '');
        setTitle((made[0]?.title ?? '').slice(0, 100));
        changed();
        setStatus(`${many(made.length, 'slide')} ready to edit.`);
        // On a narrow screen the slides are below the form.
        requestAnimationFrame(() => { if ((stage.current?.getBoundingClientRect().top ?? 0) > innerHeight / 2) stage.current?.scrollIntoView({ block: 'start' }); });
      };
      setStatus('');
      guarded(handEdits.current !== before, 'You changed them while the new ones were written.', show);
    } catch (err) {
      if (deck.current === open) {
        setStatus(controller.signal.aborted ? 'Stopped. Your slides are as they were.' : '');
        if (!controller.signal.aborted) setError(messageOf(err));
      }
    } finally {
      if (abortRef.current === controller || !abortRef.current) { abortRef.current = null; setBusy(false); }
    }
  };

  // ---- Files ----

  const drawAll = async (mime: 'image/png' | 'image/jpeg') => {
    const sheet = document.createElement('canvas');
    const files: Uint8Array[] = [];
    const over: number[] = [];
    for (const [index, slide] of slides.entries()) {
      const photo = slide.imageDataUrl ? await loadImage(slide.imageDataUrl) : null;
      if (!renderSlide(sheet, { slide, index, total: slides.length, format, themeId, density, brand, label, bgImage: photo }).fits) over.push(index + 1);
      files.push(dataUrlToBytes(sheet.toDataURL(mime, mime === 'image/jpeg' ? 0.92 : undefined)));
    }
    return { files, note: over.length ? ` Text does not fit on ${over.length === 1 ? 'slide' : 'slides'} ${over.join(', ')}.` : '' };
  };
  const name = fileName(title || slides[0]?.title || '');
  const words = () => new TextEncoder().encode(post + '\n');
  const download = async (kind: 'zip' | 'pdf') => {
    if (!slides.length || exporting) return;
    setExporting(true);
    setStatus('Making the file…');
    try {
      const { files, note } = await drawAll(kind === 'zip' ? 'image/png' : 'image/jpeg');
      if (kind === 'zip') {
        const pictures = files.map((bytes, i) => ({ name: `${name}-${String(i + 1).padStart(2, '0')}.png`, bytes }));
        triggerDownload(buildZip([...pictures, { name: 'post.txt', bytes: words() }]), `${name}.zip`, 'application/zip');
        setStatus(`Downloaded ${many(files.length, 'picture')} and the post text.${note}`);
      } else {
        triggerDownload(buildSlidesPdf(files.map((jpegBytes) => ({ jpegBytes, width: spec.width, height: spec.height }))), `${name}.pdf`, 'application/pdf');
        setStatus(`Downloaded a PDF with ${many(files.length, 'page')}.${note}`);
      }
    } catch (err) {
      setStatus('The file could not be made: ' + messageOf(err));
    } finally {
      setExporting(false);
    }
  };
  const downloadSlide = () => {
    if (!canvasRef.current || !currentSlide) return;
    triggerDownload(dataUrlToBytes(canvasRef.current.toDataURL('image/png')), `${name}-${String(active + 1).padStart(2, '0')}.png`, 'image/png');
    setStatus(`Downloaded slide ${active + 1}.${fits ? '' : ' Its text does not fit.'}`);
  };
  const downloadText = () => { triggerDownload(words(), `${name}.txt`, 'text/plain'); setStatus('Downloaded the post text.'); };
  const copyText = async () => {
    try {
      await navigator.clipboard.writeText(post);
      toast('Post text copied');
    } catch {
      toast('This browser does not let the app copy. Select the post text instead.');
    }
  };

  // ---- Drafts ----

  const saveDraft = async () => {
    if (saving || !slides.length) return;
    const at = changes.current;
    const open = deck.current;
    setSaving(true);
    try {
      const payload = {
        title: (title.trim() || slides[0]?.title || 'Untitled carousel').slice(0, 140),
        format,
        theme_id: activeTemplateId ? `tpl_${activeTemplateId}` : themeId,
        density,
        raw_text: written.current ?? text,
        brand_kit_id: activeKitId || null,
        slides: slides.map(({ imageDataUrl: _photo, ...rest }) => rest),
        caption: caption ?? titlesOf(slides).slice(0, MOST_CAPTION),
      };
      const res = savedId
        ? await api<{ carousel: SavedCarousel }>(`/api/studio/carousels/${savedId}`, 'PATCH', payload)
        : await api<{ carousel: SavedCarousel }>('/api/studio/carousels', 'POST', payload);
      if (deck.current === open) {
        setSavedId(res.carousel.id);
        const photos = slides.some((s) => s.imageDataUrl);
        if (changes.current === at && !photos) setUnsaved(false);
        toast(photos ? 'Carousel saved to your account, without its photos' : 'Carousel saved to your account');
      }
      await refreshLibrary();
    } catch (err) {
      toast('Could not save: ' + messageOf(err));
    } finally {
      setSaving(false);
    }
  };

  const loadDraft = (c: SavedCarousel) => {
    const kit = kits.find((k) => k.id === c.brand_kit_id);
    const base = { ...DEFAULT_BRAND, ...kit?.config };
    const tplId = (c.theme_id as string).startsWith('tpl_') ? (c.theme_id as string).slice(4) : '';
    const tpl = tplId ? savedTemplates.find((t) => t.id === tplId) : undefined;
    const lost = !tpl && (!!tplId || (c.theme_id === 'reference' && !kit?.config.reference));
    begin(c.slides, !c.slides.length);
    setSavedId(c.id);
    setUnsaved(false);
    setTitle(c.title);
    setNamed(true);
    setFormat(c.format);
    setDensity(c.density);
    setText(c.raw_text);
    setOrder((o) => ({ ...o, source: 'brief', brief: c.raw_text }));
    if (c.slides.length) written.current = c.raw_text;
    setCaption(!c.caption || c.caption === titlesOf(c.slides).slice(0, MOST_CAPTION) ? null : c.caption);
    setActiveKitId(kit?.id ?? '');
    setActiveTemplateId(tpl?.id ?? '');
    setBrand(tpl ? { ...base, accent: '', background: '', reference: tpl.config } : base);
    setThemeId(tpl ? 'reference' : lost ? firstTheme(removed) : themeOf(c.theme_id, kit?.config).id);
    setStatus(lost ? `Opened “${c.title}”. Its template was deleted, so it has another theme now.` : `Opened “${c.title}”.`);
  };
  const openDraft = (c: SavedCarousel) => {
    if (unsaved) ask({ title: 'Open this draft?', text: 'The carousel on the screen has changes that are not saved.', ok: 'Open', danger: true, run: () => loadDraft(c) });
    else loadDraft(c);
  };
  const deleteDraft = (c: SavedCarousel) => ask({
    title: 'Delete this draft?', text: `“${c.title}” is deleted for good.`, ok: 'Delete', danger: true,
    run: async () => {
      try {
        await api(`/api/studio/carousels/${c.id}`, 'DELETE');
        setSavedId((id) => (id === c.id ? null : id));
        if (savedId === c.id) setUnsaved(true);
        await refreshLibrary();
        toast('Draft deleted');
      } catch (err) {
        toast('Could not delete: ' + messageOf(err));
      }
    },
  });

  // A deck that was chosen under Artifacts, as soon as the library is here with its kits and templates.
  const askedDeck = useStore(studio, (s) => s.deck);
  useEffect(() => {
    const wanted = askedDeck && drafts.find((c) => c.id === askedDeck);
    if (!wanted) return;
    studio.set({ deck: '' });
    openDraft(wanted);
  }, [askedDeck, drafts]);

  // ---- Templates and themes ----

  const chooseTemplate = (t: SavedTemplate) => {
    setActiveTemplateId(t.id);
    setThemeId('reference');
    setFormat(t.format);
    setBrand((b) => ({ ...b, accent: '', background: '', reference: t.config }));
  };
  const chooseTheme = (id: ThemeId) => {
    setActiveTemplateId('');
    setThemeId(id);
    setBrand((b) => ({ ...b, accent: '', background: '', reference: id === 'reference' ? own : kitReference }));
  };

  /** Takes the style of a file as a theme, and saves it as an editable template. */
  const applyTemplate = (t: Template) => {
    const content = contentOf(t.text);
    guarded(!!content && edited, `The text of ${t.name} takes the place of the slides that you changed.`, () => void useStyle(t, content));
  };
  const useStyle = async (t: Template, content: string) => {
    const reference = toReference(t.name, t.look);
    const nextFormat = formatFor(t.look) ?? format;
    setActiveTemplateId('');
    setBrand((b) => ({ ...b, accent: '', background: '', reference }));
    setThemeId('reference');
    setFormat(nextFormat);
    if (content) {
      begin(slides, true);
      setSavedId(null);
      setText(content.slice(0, MOST_TEXT));
      setWay('text');
      changed();
    }
    const missing = t.unread.length ? ` ${t.unread.length} pages could not be read.` : '';
    toast(content.length > MOST_TEXT ? `The text of ${t.name} is too long, so its end was left out.${missing}` : `Your slides have the style of ${t.name} now.${missing}`);
    await keepTemplate(`Style of ${t.name}`, t.name, nextFormat, reference);
  };
  const keepTemplate = async (wanted: string, source: string, nextFormat: FormatId, config: Reference) => {
    try {
      const { template: made } = await api<{ template: SavedTemplate }>('/api/studio/templates', 'POST', { name: wanted.slice(0, 80), source, format: nextFormat, config });
      setSavedTemplates((list) => [made, ...list.filter((x) => x.id !== made.id)]);
      chooseTemplate(made);
      await refreshLibrary();
      return made;
    } catch (err) {
      toast('The template could not be saved: ' + messageOf(err));
      return null;
    }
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

  /** Makes a template of the person from the theme that is shown. */
  const saveCurrentAsTemplate = async () => {
    const wanted = `${theme.name} Custom`;
    const made = await keepTemplate(wanted, theme.id, format, themeId === 'reference' && brand.reference
      ? { ...brand.reference, name: wanted.slice(0, 60), bg: brand.background || brand.reference.bg, accent: brand.accent || brand.reference.accent }
      : {
        name: wanted.slice(0, 60), bg: brand.background || theme.bg, ink: theme.ink, accent: brand.accent || theme.accent, surface: theme.surface,
        headingFont: theme.headingFont, bodyFont: theme.bodyFont,
        paper: theme.motif === 'notebook' ? 'lined' : theme.motif === 'dot-grid' ? 'dots' : 'plain',
        frame: theme.motif === 'broadsheet' ? 'double' : 'none', spiral: false,
      });
    if (made) toast(`Saved “${made.name}” as your template`);
  };

  /** Asks the model for another look of the template that is open. */
  const refineTemplate = async (instruction: string): Promise<boolean> => {
    if (!template || refining) return false;
    const { id } = template;
    setRefining(true);
    try {
      if (!await flushTemplate(id)) return false;
      const { template: next } = await api<{ template: SavedTemplate }>(`/api/studio/templates/${id}/refine`, 'POST', { instruction, model: order.model || undefined });
      setSavedTemplates((list) => list.map((t) => (t.id === id ? next : t)));
      if (activeTemplate.current === id) chooseTemplate(next);
      setTemplateSaveStates((states) => ({ ...states, [id]: 'saved' }));
      return true;
    } catch (err) {
      toast('Could not change the template: ' + messageOf(err));
      return false;
    } finally {
      setRefining(false);
    }
  };

  const deleteTemplate = (t: SavedTemplate) => ask({
    title: 'Delete this template?', text: `“${t.name}” is deleted for good. Drafts that use it get another theme.`, ok: 'Delete', danger: true,
    run: async () => {
      try {
        await flushTemplate(t.id);
        await api(`/api/studio/templates/${t.id}`, 'DELETE');
        setSavedTemplates((list) => list.filter((x) => x.id !== t.id));
        if (activeTemplate.current === t.id) chooseTheme(firstTheme(removed));
        toast('Template deleted');
      } catch (err) {
        toast('Could not delete the template: ' + messageOf(err));
      }
    },
  });
  const removeTheme = (t: ThemeSpec) => {
    const next = [...removed, t.id];
    setPrefs({ hidden_themes: next });
    if (!template && themeId === t.id) chooseTheme(firstTheme(next));
    toast(`${t.name} is removed. You can restore it below the themes.`);
  };
  const canRemove = (id: ThemeId) => !removed.includes(id) && shownThemes(removed).length > 1;

  const saveBrandKit = async () => {
    const kit = kits.find((k) => k.id === activeKitId);
    const kitName = (kit?.config.reference && kit.name) || brand.author?.trim() || brand.handle?.trim() || 'My Brand Kit';
    try {
      if (activeKitId) {
        await api(`/api/studio/brand-kits/${activeKitId}`, 'PATCH', { name: kitName, is_default: true, config: brand });
      } else {
        const res = await api<{ brand_kit: BrandKit }>('/api/studio/brand-kits', 'POST', { name: kitName, is_default: true, config: brand });
        setActiveKitId(res.brand_kit.id);
      }
      await refreshLibrary();
      toast('Brand kit saved');
    } catch (err) {
      toast('Could not save brand kit: ' + messageOf(err));
    }
  };
  const chooseKit = (id: string) => {
    setActiveKitId(id);
    const kit = kits.find((k) => k.id === id);
    if (!kit) return;
    setBrand((b) => ({ ...DEFAULT_BRAND, ...kit.config, ...(template ? { accent: '', background: '', reference: template.config } : { reference: kit.config.reference ?? (themeId === 'reference' ? b.reference : undefined) }) }));
  };

  return (
    <div className="studio">
      <div className="studio-head">
        <input className="input studio-title" aria-label="Carousel title" placeholder="Untitled carousel" maxLength={100} value={title} onChange={(e) => { setTitle(e.target.value); setNamed(true); changed(); }} />
        <select className="input" aria-label="Format" value={format} onChange={(e) => { setFormat(e.target.value as FormatId); if (!follows) changed(); }}>
          {FORMAT_LIST.map((f) => <option key={f.id} value={f.id}>{f.label} {f.ratio}</option>)}
        </select>
        <div className="studio-head-end">
          <button type="button" className="btn" onClick={startNew}><Icon name="plus" size="sm" />New</button>
          <button type="button" className="btn" disabled={saving || !slides.length} onClick={() => void saveDraft()}>{saving ? 'Saving…' : 'Save draft'}</button>
          <MenuButton label="Download" face="btn primary" disabled={exporting || !slides.length} icon="download" items={[
            { label: 'All slides and text (ZIP)', icon: 'download', run: () => void download('zip') },
            { label: 'PDF for LinkedIn', icon: 'file', run: () => void download('pdf') },
            { label: 'This slide (PNG)', icon: 'image', run: downloadSlide },
            { label: 'Post text (TXT)', icon: 'logs', run: downloadText },
            { label: 'Copy post text', icon: 'copy', run: () => void copyText() },
          ]} />
        </div>
      </div>

      <div className="studio-box">
        <div className="studio-cols">
          <section className="studio-pane studio-panel" aria-label="Studio tools">
            <div className="studio-panel-tabs" role="tablist" aria-label="Studio tools">
              {TABS.map(([id, text]) => (
                <button key={id} type="button" role="tab" id={`${ids}-${id}`} aria-selected={panel === id} aria-controls={`${ids}-panel`} tabIndex={panel === id ? 0 : -1} onKeyDown={selectWithKeys} onClick={() => setPanel(id)}>
                  {text}{id === 'drafts' && drafts.length > 0 ? ` (${drafts.length})` : ''}
                </button>
              ))}
            </div>
            <div className="studio-panel-body" role="tabpanel" id={`${ids}-panel`} aria-labelledby={`${ids}-${panel}`}>
              {panel === 'write' && (
                <WritePanel way={way} setWay={setWay} order={order} change={(patch) => setOrder((o) => ({ ...o, ...patch }))} busy={busy} error={error} generate={generate} stop={() => abortRef.current?.abort()}
                  text={text} setText={changeText} density={density} setDensity={(d) => { setDensity(d); if (!follows) changed(); }} follows={follows} refit={refit} recipe={applyRecipe} />
              )}
              {panel === 'design' && (
                <DesignPanel key={fromChat?.id ?? ''} shown={{ slide: slides[0] ?? BLANK, total: Math.max(1, slides.length), format, density, brand, label }}
                  templates={savedTemplates} themes={shownThemes(removed, template ? undefined : themeId)} own={own} themeId={themeId} activeTemplate={template}
                  chooseTemplate={(t) => { chooseTemplate(t); if (!follows) changed(); }} chooseTheme={(id) => { chooseTheme(id); if (!follows) changed(); }} deleteTemplate={deleteTemplate}
                  removeTheme={removeTheme} removable={canRemove} removed={removed.length} restore={() => setPrefs({ hidden_themes: [] })}
                  keepAsTemplate={() => void saveCurrentAsTemplate()} themeName={theme.name} fromFile={!!fromChat} model={order.model} useFile={applyTemplate}
                  editor={{ update: updateActiveTemplate, state: templateSaveStates[activeTemplateId] ?? 'idle', refining, refine: refineTemplate }} />
              )}
              {panel === 'brand' && <BrandPanel brand={brand} change={(patch) => setBrand((b) => ({ ...b, ...patch }))} kits={kits} kit={activeKitId} chooseKit={chooseKit} save={() => void saveBrandKit()} theme={theme} />}
              {panel === 'drafts' && (drafts.length ? (
                <ul className="studio-drafts" aria-label="Saved drafts">
                  {drafts.map((c) => (
                    <li key={c.id} className={savedId === c.id ? 'active' : ''}>
                      <button type="button" className="studio-draft" aria-current={savedId === c.id || undefined} onClick={() => openDraft(c)}><b>{c.title}</b><small className="muted">{many(c.slides.length, 'slide')} · {FORMATS[c.format]?.label ?? c.format}</small></button>
                      <button type="button" className="icon-btn sm" aria-label={`Delete draft ${c.title}`} title="Delete" onClick={() => deleteDraft(c)}><Icon name="trash" size="sm" /></button>
                    </li>
                  ))}
                </ul>
              ) : <p className="muted">No drafts yet. Save draft keeps a carousel in your account.</p>)}
            </div>
          </section>

          <section className="studio-pane studio-stage" aria-label="Preview" ref={stage}>
            {currentSlide ? (
              <>
                <div className="studio-canvas-wrap" role="tabpanel" id={`${ids}-slide`} aria-labelledby={`${ids}-slide-${active}`} tabIndex={0}>
                  <canvas ref={canvasRef} className="studio-canvas" role="img" aria-label={`${currentSlide.title || 'Slide'}. ${currentSlide.lines.join(' ')}`} />
                </div>
                <div className="studio-strip" role="tablist" aria-label="Slides">
                  {slides.map((s, i) => (
                    <button key={s.id + i} type="button" role="tab" id={`${ids}-slide-${i}`} aria-label={`Slide ${i + 1}`} aria-selected={i === active} aria-controls={`${ids}-slide`} tabIndex={i === active ? 0 : -1}
                      title={`${s.title || 'Slide'} — ${LAYOUT_LABELS[s.layout] ?? s.layout}`} onKeyDown={selectWithKeys} onClick={() => setActive(i)}>
                      <Thumb slide={s} index={i} total={slides.length} format={format} themeId={themeId} density={density} brand={brand} label={label} width={72} />
                      <span>{i + 1}</span>
                    </button>
                  ))}
                </div>
              </>
            ) : <div className="studio-canvas-wrap"><p className="muted">Your slides show here.</p></div>}
            {!fits && currentSlide && <p className="error small">The text does not fit on this slide. Shorten it, or choose a smaller text size.</p>}
            <p className="small muted" role="status">{status}</p>
          </section>

          {currentSlide && (
            <section className="studio-pane studio-edit" aria-label="Edit">
              <SlideEditor slide={currentSlide} at={active} count={slides.length} most={MOST_SLIDES} update={updateSlide} add={addSlide} remove={removeSlide} move={moveSlide} photo={(f) => void addPhoto(f)} />
              <hr />
              <label className="field">
                <span className="studio-line"><span>Post text</span><small className="muted">{post.length.toLocaleString()} characters</small></span>
                <textarea className="input area" aria-label="Post text" rows={6} maxLength={MOST_CAPTION} value={post} onChange={(e) => { setCaption(e.target.value); editedByHand(); }} />
              </label>
              <p className="muted small">The words to post with the slides. The ZIP holds them too.{caption !== null && <> <button type="button" className="link-btn" onClick={() => { setCaption(null); changed(); }}>Use the words of the slides</button></>}</p>
            </section>
          )}
        </div>
      </div>
    </div>
  );
}
const BLANK: Slide = { id: 'blank', layout: 'cover_hook', title: 'Your title', lines: ['A short line'] };
