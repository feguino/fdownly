import React from 'react';
import ReactDOM from 'react-dom/client';
import App from './App';
import { startLanguage } from '@/lib/language';
import '@fontsource-variable/geist';
import '@fontsource-variable/vazirmatn';
import '@/styles/globals.css';

// The language first, so nothing shows in another one.
void startLanguage().finally(() => {
  ReactDOM.createRoot(document.getElementById('root')!).render(
    <React.StrictMode>
      <App />
    </React.StrictMode>
  );
});
