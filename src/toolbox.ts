export interface DockableBoxOptions {
  box: HTMLElement;
  dock: HTMLElement;
  handle: HTMLElement;
  toggle: HTMLButtonElement;
  storageKey: string;
  snapDistance?: number;
}

interface BoxState {
  floating: boolean;
  x: number;
  y: number;
}

export class DockableBox {
  private readonly box: HTMLElement;
  private readonly dock: HTMLElement;
  private readonly handle: HTMLElement;
  private readonly toggle: HTMLButtonElement;
  private readonly storageKey: string;
  private readonly snapDistance: number;
  private floating = false;
  private dragOffsetX = 0;
  private dragOffsetY = 0;
  private dragging = false;

  constructor(options: DockableBoxOptions) {
    this.box = options.box;
    this.dock = options.dock;
    this.handle = options.handle;
    this.toggle = options.toggle;
    this.storageKey = options.storageKey;
    this.snapDistance = options.snapDistance ?? 56;
    this.restore();
    this.bind();
    this.render();
  }

  isFloating(): boolean {
    return this.floating;
  }

  dockBox(): void {
    this.floating = false;
    this.persist();
    this.render();
  }

  floatBox(x?: number, y?: number): void {
    const rect = this.box.getBoundingClientRect();
    this.floating = true;
    this.render();
    this.place(x ?? Math.max(380, rect.left + 80), y ?? 160);
    this.persist();
  }

  toggleDock(): void {
    if (this.floating) this.dockBox();
    else this.floatBox();
  }

  private bind(): void {
    this.toggle.addEventListener("click", (event) => {
      event.stopPropagation();
      this.toggleDock();
    });

    this.handle.addEventListener("pointerdown", (event) => {
      if ((event.target as HTMLElement).closest("button")) return;
      event.preventDefault();
      const rect = this.box.getBoundingClientRect();
      this.dragging = true;
      document.body.classList.add("dragging-box");
      this.dragOffsetX = event.clientX - rect.left;
      this.dragOffsetY = event.clientY - rect.top;
      this.handle.setPointerCapture(event.pointerId);
      if (!this.floating) {
        this.floating = true;
        this.place(rect.left, rect.top);
        this.render();
      }
    });

    this.handle.addEventListener("pointermove", (event) => {
      if (!this.dragging) return;
      const x = event.clientX - this.dragOffsetX;
      const y = event.clientY - this.dragOffsetY;
      this.place(x, y);
      this.dock.classList.toggle("snap-ready", this.nearDock());
    });

    const endDrag = () => {
      if (!this.dragging) return;
      this.dragging = false;
      document.body.classList.remove("dragging-box");
      this.dock.classList.remove("snap-ready");
      window.getSelection()?.removeAllRanges();
      if (this.nearDock()) {
        this.dockBox();
        return;
      }
      this.persist();
    };

    this.handle.addEventListener("pointerup", endDrag);
    this.handle.addEventListener("pointercancel", endDrag);
    window.addEventListener("resize", () => {
      if (this.floating) {
        const rect = this.box.getBoundingClientRect();
        this.place(rect.left, rect.top);
      }
    });
  }

  private nearDock(): boolean {
    const box = this.box.getBoundingClientRect();
    const dock = this.dock.getBoundingClientRect();
    const pad = this.snapDistance;
    return !(
      box.right < dock.left - pad ||
      box.left > dock.right + pad ||
      box.bottom < dock.top - pad ||
      box.top > dock.bottom + pad
    );
  }

  private place(x: number, y: number): void {
    const width = this.box.offsetWidth || 320;
    const height = this.box.offsetHeight || 240;
    const maxX = Math.max(8, window.innerWidth - width - 8);
    const maxY = Math.max(8, window.innerHeight - height - 8);
    const left = Math.min(Math.max(8, x), maxX);
    const top = Math.min(Math.max(8, y), maxY);
    this.box.style.left = `${left}px`;
    this.box.style.top = `${top}px`;
  }

  private render(): void {
    this.box.classList.toggle("floating", this.floating);
    this.dock.classList.toggle("occupied", !this.floating);
    this.dock.classList.toggle("vacant", this.floating);
    this.toggle.textContent = this.floating ? "DOCK" : "FLOAT";
    this.toggle.title = this.floating ? "Snap back to the sidebar" : "Detach into a floating box";
    if (this.floating) {
      document.body.append(this.box);
    } else {
      this.box.style.left = "";
      this.box.style.top = "";
      this.dock.append(this.box);
    }
  }

  private persist(): void {
    const rect = this.box.getBoundingClientRect();
    const state: BoxState = {
      floating: this.floating,
      x: rect.left,
      y: rect.top,
    };
    localStorage.setItem(this.storageKey, JSON.stringify(state));
  }

  private restore(): void {
    const raw = localStorage.getItem(this.storageKey);
    if (!raw) return;
    try {
      const state = JSON.parse(raw) as BoxState;
      this.floating = Boolean(state.floating);
      if (this.floating) this.place(state.x, state.y);
    } catch {
      this.floating = false;
    }
  }
}
