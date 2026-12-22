/** Texts of the popup, the settings page, the context menu and notifications. */
import ptBR from '@/locales/pt-BR/ui.json';
import de from '@/locales/de/ui.json';
import hi from '@/locales/hi/ui.json';
import id from '@/locales/id/ui.json';
import ar from '@/locales/ar/ui.json';
import en from '@/locales/en/ui.json';
import es from '@/locales/es/ui.json';
import fa from '@/locales/fa/ui.json';
import fr from '@/locales/fr/ui.json';
import ru from '@/locales/ru/ui.json';
import zhCN from '@/locales/zh-CN/ui.json';
import { translator } from './translator';

export const t = translator<typeof en>({ en, es, fa, fr, ru, 'zh-CN': zhCN, 'pt-BR': ptBR, de, hi, id, ar });
