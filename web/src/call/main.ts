import { CallPage } from './page.ts';

/** Ce que WebView2 met dans la page pour parler à l'app. */
type App = {
  postMessage(message: unknown): void;
  addEventListener(type: 'message', listener: (event: MessageEvent) => void): void;
};

const app = (window as unknown as { chrome: { webview: App } }).chrome.webview;
const page = new CallPage(document.body, (answer) => app.postMessage(answer));
app.addEventListener('message', ({ data }) => page.obey(data));
app.postMessage({ did: 'ready' });
