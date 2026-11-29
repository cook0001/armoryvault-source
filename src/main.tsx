import ReactDOM from 'react-dom/client';
import App from './App';
import './index.css';
import { setupDesktopBridge } from './bridge/tauriBridge';
import { applyTheme, getStoredTheme } from './utils/themeEngine';

applyTheme(getStoredTheme());

setupDesktopBridge().then(() => {
  ReactDOM.createRoot(document.getElementById('root')!).render(<App />);
});
