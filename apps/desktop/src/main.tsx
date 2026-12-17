import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { WindowBar } from '@/components/layout/WindowBar';
import { App } from '@/app/App';
import '@/styles/global.css';

const root = document.getElementById('root');
if (!root) throw new Error('index.html has no #root element');

createRoot(root).render(
  <StrictMode>
    <WindowBar />
    <div className="min-h-0 flex-1">
      <App />
    </div>
  </StrictMode>,
);
