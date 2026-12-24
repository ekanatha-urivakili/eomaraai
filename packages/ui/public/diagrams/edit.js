'use strict';
// The editor for a diagram, on the same page rules as frame.js: no origin, no session and no network. The buttons are part of
// the app around it, which sends their names. What it gives back is a picture and a draw.io file.
(() => {
  const TEXT = 'whiteSpace=wrap;html=1;fontSize=14;';
  const SHAPES = {
    box: ['rounded=1;arcSize=8;fillColor=#dae8fc;strokeColor=#6c8ebf;', 140, 60, 'Box'],
    storage: ['shape=cylinder3;boundedLbl=1;backgroundOutline=1;size=12;fillColor=#d5e8d4;strokeColor=#82b366;', 110, 80, 'Storage'],
    queue: ['shape=hexagon;perimeter=hexagonPerimeter2;fixedSize=1;size=16;fillColor=#ffe6cc;strokeColor=#d79b00;', 140, 60, 'Queue'],
    decision: ['rhombus;fillColor=#fff2cc;strokeColor=#d6b656;', 130, 80, 'Decision?'],
    group: ['rounded=0;verticalAlign=top;container=1;collapsible=0;fillColor=#f5f5f5;strokeColor=#b3b3b3;', 320, 200, 'Group'],
    text: ['text;strokeColor=none;fillColor=none;align=center;', 120, 30, 'Text'],
  };
  const ARROW = 'edgeStyle=orthogonalEdgeStyle;rounded=1;html=1;fontSize=12;endArrow=block;endFill=1;';
  const stage = document.getElementById('stage');
  let graph = null;
  let undo = null;

  const tell = () => send({ state: { undo: undo.canUndo(), redo: undo.canRedo(), selected: graph.getSelectionCount(), changed: undo.indexOfNextAdd !== 0 } });

  // Here a label is part of the page and not of a picture. Nothing in it could run or load, but a broken picture says so all the time.
  function tame(doc) {
    for (const el of doc.getElementsByTagName('*')) {
      for (const name of ['value', 'label']) {
        const text = el.getAttribute(name);
        if (!text?.includes('<')) continue;
        const label = new DOMParser().parseFromString(text, 'text/html');
        for (const bad of label.querySelectorAll('img,svg,math,picture,video,audio,iframe,object,embed,script,style,link,meta,base,form,input,button')) bad.remove();
        for (const x of label.querySelectorAll('*')) for (const a of [...x.attributes]) if (/^on|href$|src$/i.test(a.name)) x.removeAttribute(a.name);
        el.setAttribute(name, label.body.innerHTML);
      }
    }
  }

  async function open(code) {
    if (typeof code !== 'string' || code.length > (code.startsWith('<') ? MAX_FILE : MAX_CODE)) throw new Error('the diagram is too long');
    if (graph) { graph.destroy(); stage.replaceChildren(); }
    const doc = mxUtils.parseXml(toXml(code));
    if (doc.getElementsByTagName('parsererror').length || doc.documentElement.nodeName !== 'mxGraphModel') throw new Error('this is not a draw.io diagram');
    tame(doc);
    graph = new Graph(stage);
    new mxCodec(doc).decode(doc.documentElement, graph.getModel());
    await arrange(graph, code);
    graph.setConnectable(true);
    graph.setAllowDanglingEdges(false);
    graph.setMultigraph(true);
    graph.setTooltips(false);
    graph.setPanning(true);
    graph.setDropEnabled(true);
    graph.graphHandler.guidesEnabled = true;
    graph.graphHandler.getInitialCellForEvent = (me) => me.getCell(); // the box that was clicked, and not the group around it
    graph.centerZoom = false;
    graph.createCurrentEdgeStyle = () => ARROW;
    graph.connectionHandler.createEdgeState = () => null;
    graph.cellEditor.blurEnabled = true;
    new mxRubberband(graph);
    undo = new mxUndoManager();
    const note = (_, e) => { undo.undoableEditHappened(e.getProperty('edit')); tell(); };
    graph.getModel().addListener(mxEvent.UNDO, note);
    graph.view.addListener(mxEvent.UNDO, note);
    graph.getSelectionModel().addListener(mxEvent.CHANGE, tell);
    const keys = new mxKeyHandler(graph, document);
    keys.isGraphEvent = () => true; // there is nothing else on this page
    keys.bindKey(46, act.remove);
    keys.bindKey(8, act.remove);
    keys.bindKey(113, act.rename);
    keys.bindKey(13, act.rename);
    keys.bindControlKey(90, act.undo);
    keys.bindControlShiftKey(90, act.redo);
    keys.bindControlKey(89, act.redo);
    keys.bindControlKey(65, () => graph.selectAll());
    const move = (x, y) => () => { if (graph.getSelectionCount()) graph.moveCells(graph.getSelectionCells(), x, y); };
    for (const [key, x, y] of [[37, -10, 0], [38, 0, -10], [39, 10, 0], [40, 0, 10]]) keys.bindKey(key, move(x, y));
    // The page around may still be opening this frame, and then it has no size.
    for (let i = 0; i < 100 && !stage.clientWidth; i++) await new Promise((done) => setTimeout(done, 30));
    act.fit();
    tell();
  }

  const act = {
    undo() { undo.undo(); tell(); },
    redo() { undo.redo(); tell(); },
    remove() { if (!graph.isSelectionEmpty()) graph.removeCells(graph.getSelectionCells(), true); },
    rename() { const cell = graph.getSelectionCell(); if (cell) graph.startEditingAtCell(cell); },
    bigger() { graph.zoomIn(); },
    smaller() { graph.zoomOut(); },
    fit() {
      const b = graph.getGraphBounds();
      const { scale: s, translate: t } = graph.view;
      const [w, h] = [b.width / s, b.height / s];
      if (!w || !h) return;
      const scale = Math.max(0.2, Math.min(1.2, (stage.clientWidth - 48) / w, (stage.clientHeight - 48) / h));
      const at = (room, size, from, moved) => Math.max(24 / scale, (room / scale - size) / 2) - (from / s - moved);
      graph.view.scaleAndTranslate(scale, at(stage.clientWidth, w, b.x, t.x), at(stage.clientHeight, h, b.y, t.y));
    },
    add(name) {
      const [style, w, h, label] = SHAPES[name] ?? SHAPES.box;
      const chosen = graph.getSelectionCell();
      const { scale, translate } = graph.view;
      const from = chosen && graph.getModel().isVertex(chosen) ? graph.view.getState(chosen) : null;
      // To the right of what is selected, and joined to it, or in the middle of what is in view.
      const x = from ? (from.x + from.width) / scale - translate.x + 60 : (stage.scrollLeft + stage.clientWidth / 2) / scale - translate.x - w / 2;
      const y = from ? from.getCenterY() / scale - translate.y - h / 2 : (stage.scrollTop + stage.clientHeight / 2) / scale - translate.y - h / 2;
      let cell;
      graph.getModel().beginUpdate();
      try {
        cell = graph.insertVertex(graph.getDefaultParent(), null, label, Math.round(x), Math.round(y), w, h, style + TEXT);
        if (name === 'group') graph.orderCells(true, [cell]);
        else if (from && name !== 'text') graph.insertEdge(graph.getDefaultParent(), null, '', chosen, cell, ARROW);
      } finally { graph.getModel().endUpdate(); }
      graph.setSelectionCell(cell);
      graph.scrollCellToVisible(cell);
    },
    /** Joins the selected shapes in the order in which they were chosen. For a finger or a keyboard, in place of dragging. */
    join() {
      const cells = graph.getSelectionCells().filter((c) => graph.getModel().isVertex(c));
      graph.getModel().beginUpdate();
      try { for (let i = 1; i < cells.length; i++) graph.insertEdge(graph.getDefaultParent(), null, '', cells[i - 1], cells[i], ARROW); } finally { graph.getModel().endUpdate(); }
    },
    all() { graph.selectAll(); },
    save() { graph.stopEditing(false); graph.clearSelection(); send({ saved: result(graph) }); },
  };

  addEventListener('message', async (event) => {
    if (event.source !== parent) return;
    const { edit, act: name, shape } = event.data ?? {};
    try {
      if (typeof edit === 'string') await open(edit.trim());
      else if (graph && Object.hasOwn(act, name)) act[name](shape);
    } catch (err) { send({ failed: String(err?.message ?? err).slice(0, 300) }); }
  });
  send({ editor: typeof Graph === 'function' && typeof mxUndoManager === 'function' });
})();
