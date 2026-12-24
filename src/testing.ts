// What the browser has and jsdom does not, for every test: popovers and media queries.
if (typeof window !== "undefined") {
  window.matchMedia ??= (media: string) =>
    ({ media, matches: false, addEventListener() {}, removeEventListener() {} }) as unknown as MediaQueryList;
  Element.prototype.scrollIntoView ??= () => {};
  // jsdom hides a popover that was never shown, from queries by role too.
  HTMLElement.prototype.showPopover ??= function (this: HTMLElement) {
    this.style.display = "block";
  };
  HTMLElement.prototype.hidePopover ??= function (this: HTMLElement) {
    this.style.display = "";
  };
}
export {};
