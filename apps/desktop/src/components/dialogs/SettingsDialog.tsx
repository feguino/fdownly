import { appColor } from "@/lib/app-colors";
import { useState, useCallback, useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { open as openUrl } from '@tauri-apps/plugin-shell';
import {
  Settings2,
  Wrench,
  Package,
  Globe,
  ShieldAlert,
  Code,
  Check,
  Folder,
  FolderOpen,
  Palette,
  Monitor,
  Moon,
  Sun,
  Gauge,
  Network,
  Info,
  Loader2,
  RotateCcw,
  Bell,
  Tag,
  RefreshCw,
  Download,
  Layers,
  Pencil,
  Plus,
  Trash2,
  MessageSquare,
  KeyRound,
  Search,
  HardDrive,
  Cable,
  PackageOpen,
  Archive,
  SlidersHorizontal,
  Magnet,
  Coffee,
  LayoutList,
} from "@/components/ui/icons";

import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
  DialogFooter,
} from '@/components/ui/dialog';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';
import { ScrollArea } from '@/components/ui/scroll-area';
import { Separator } from '@/components/ui/separator';
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select';

import { useUIStore } from '@/stores/ui';
import { useSettingsStore } from '@/stores/settings';
import { BrowserPairing } from '@/components/settings/BrowserPairing';
import { BrowserIntegrationStatus } from '@/components/settings/BrowserIntegration';
import { BrowserSetup } from '@/components/settings/BrowserSetup';
import { useCategoryStore, Category, translateCategoryName } from '@/stores/categories';
import { SavedLogins } from '@/components/settings/SavedLogins';
import { NetworkAdapterSetting } from '@/components/settings/NetworkAdapterSetting';
import { SiteRules } from '@/components/settings/SiteRules';
import { recycleBinKey } from '@/lib/app-actions';
import { getIconComponent } from '@/lib/categoryIcons';
import { CategoryDialog } from './CategoryDialog';
import type { Settings as SettingsType, Theme, ProxySettings } from '@/types';
import { useTranslation } from 'react-i18next';
import { toast } from 'sonner';
import { LOCALES } from '@/i18n/config';
import { FONTS } from '@/i18n/fonts';
import { checkForUpdates, type UpdateInfo } from '@/lib/version';
import { canCheckForUpdates } from '@/lib/distribution';
import { useUpdateStore } from '@/stores/update';
import { useViewPreferences, type Density, type ViewMode } from '@/stores/view-preferences';
import { extractionError, useExtractionStore } from '@/stores/extraction';
import { ArchivePasswords } from '@/components/settings/ArchivePasswords';
import { AfterDownloadsSetting } from '@/components/settings/AfterDownloadsSetting';
import { SettingRow } from '@/components/settings/SettingRow';
import { Dependencies } from '@/components/settings/Dependencies';
import { TorrentSettings } from '@/components/settings/TorrentSettings';
import { ExtractionPolicyForm } from '@/components/extraction/ExtractionPolicyForm';
import type { ExtractionPolicy } from '@/types';

// Sentinel Select value meaning "no explicit font override — follow the language".
const FONT_AUTO = 'auto';

type SettingsTab = 'general' | 'downloads' | 'categories' | 'notifications' | 'packages' | 'torrents' | 'extensions' | 'dependencies' | 'proxy' | 'saved-logins' | 'site-rules' | 'advanced';

const tabs: { id: SettingsTab; icon: React.ReactNode }[] = [
  { id: 'general', icon: <Settings2 className="h-[18px] w-[18px]" /> },
  { id: 'downloads', icon: <Download className="h-[18px] w-[18px]" /> },
  { id: 'categories', icon: <Folder className="h-[18px] w-[18px]" /> },
  { id: 'notifications', icon: <Bell className="h-[18px] w-[18px]" /> },
  { id: 'packages', icon: <Package className="h-[18px] w-[18px]" /> },
  { id: 'torrents', icon: <Magnet className="h-[18px] w-[18px]" /> },
  { id: 'extensions', icon: <Globe className="h-[18px] w-[18px]" /> },
  { id: 'dependencies', icon: <Wrench className="h-[18px] w-[18px]" /> },
  { id: 'proxy', icon: <ShieldAlert className="h-[18px] w-[18px]" /> },
  { id: 'saved-logins', icon: <KeyRound className="h-[18px] w-[18px]" /> },
  { id: 'site-rules', icon: <SlidersHorizontal className="h-[18px] w-[18px]" /> },
  { id: 'advanced', icon: <Code className="h-[18px] w-[18px]" /> },
];

export function SettingsDialog() {
  const { showSettingsDialog, setShowSettingsDialog, consoleLogLimits, setConsoleLogLimits } = useUIStore();
  const { settings, updateSettings } = useSettingsStore();
  const { t } = useTranslation();
  const { categories, updateCategory, removeCategory } = useCategoryStore();

  const [query, setQuery] = useState("");
  const [activeTab, setActiveTab] = useState<SettingsTab>('general');
  const [localSettings, setLocalSettings] = useState<SettingsType>(settings);
  const [categoryPaths, setCategoryPaths] = useState<Map<string, string>>(new Map());
  const [isSaving, setIsSaving] = useState(false);
  const [hasChanges, setHasChanges] = useState(false);
  const [viewMode, setViewMode] = useState<ViewMode>();
  const [density, setDensity] = useState<Density>();
  const [singleDetails, setSingleDetails] = useState<boolean>();
  const [groupByPackage, setGroupByPackage] = useState<boolean>();
  const [createPackageSubfolder, setCreatePackageSubfolder] = useState<boolean>();
  const [saveArchivePasswords, setSaveArchivePasswords] = useState<boolean>();
  const [askArchivePassword, setAskArchivePassword] = useState<boolean>();
  const [extractionPolicy, setExtractionPolicy] = useState<ExtractionPolicy>();
  const [updateResult, setUpdateResult] = useState<UpdateInfo | null>(null);
  const [isCheckingUpdate, setIsCheckingUpdate] = useState(false);
  const preferences = useViewPreferences();
  const savedExtractionPolicy = useExtractionStore((s) => s.policy);
  // Keep-awake is Windows-only; the Sleep section is hidden elsewhere.
  const [keepAwakeSupported, setKeepAwakeSupported] = useState(false);
  useEffect(() => {
    if (!('__TAURI_INTERNALS__' in window)) return;
    invoke<boolean>('keep_awake_supported').then(setKeepAwakeSupported).catch(() => setKeepAwakeSupported(false));
  }, []);

  useEffect(() => {
    if (!showSettingsDialog) {
      setQuery("");
      setViewMode(undefined);
      setDensity(undefined);
      setSingleDetails(undefined);
      setGroupByPackage(undefined);
      setCreatePackageSubfolder(undefined);
      setSaveArchivePasswords(undefined);
      setAskArchivePassword(undefined);
      setExtractionPolicy(undefined);
    }
  }, [showSettingsDialog]);

  async function handleCheckForUpdates() {
    setIsCheckingUpdate(true);
    try {
      const result = await checkForUpdates();
      setUpdateResult(result);
      if (result.latestVersion) useUpdateStore.getState().setUpdateInfo(result);
    } catch {
      toast.error(t('settings.updateCheckFailed'));
    } finally {
      setIsCheckingUpdate(false);
    }
  }
  
  // Category dialog state
  const [showCategoryDialog, setShowCategoryDialog] = useState(false);
  const [editingCategory, setEditingCategory] = useState<Category | null>(null);
  
  // Sync local settings when dialog opens or settings change
  useEffect(() => {
    if (showSettingsDialog) {
      setLocalSettings(settings);
      // Initialize category paths from categories store
      const paths = new Map<string, string>();
      categories.forEach((cat, id) => {
        paths.set(id, cat.customPath || '');
      });
      setCategoryPaths(paths);
      setHasChanges(false);
    }
  }, [showSettingsDialog, settings, categories]);

  const handleChange = useCallback(
    <K extends keyof SettingsType>(key: K, value: SettingsType[K]) => {
      setLocalSettings((prev) => ({ ...prev, [key]: value }));
      setHasChanges(true);
    },
    []
  );

  const handleCategoryPathChange = useCallback((categoryId: string, path: string) => {
    setCategoryPaths(prev => {
      const newPaths = new Map(prev);
      newPaths.set(categoryId, path);
      return newPaths;
    });
    setHasChanges(true);
  }, []);

  const handleBrowseCategoryPath = useCallback(async (categoryId: string, currentPath: string) => {
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: t('settings.selectCategoryPathTitle'),
        defaultPath: currentPath || undefined,
      });
      if (selected && typeof selected === 'string') {
        handleCategoryPathChange(categoryId, selected);
      }
    } catch (err) {
      console.error('Failed to open directory picker:', err);
    }
  }, [handleCategoryPathChange, t]);

  const handleSave = useCallback(async () => {
    try {
      setIsSaving(true);
      if (extractionPolicy) {
        try {
          await useExtractionStore.getState().setPolicy(extractionPolicy);
        } catch (err) {
          toast.error(extractionError(err));
          return;
        }
      }
      // The backend first: when it refuses the settings (an unusable proxy),
      // nothing changes and the dialog stays open.
      const next = { ...localSettings };
      if ((window as any).__TAURI_INTERNALS__ !== undefined) {
        try {
          // It registers start-at-sign-in with the OS and returns what it
          // could actually set.
          const saved = await invoke<SettingsType>('update_settings', { settings: localSettings });
          if (saved && saved.start_on_boot !== localSettings.start_on_boot) {
            next.start_on_boot = saved.start_on_boot;
            toast.error(t('settings.startOnBoot.failed'));
          }
        } catch (err) {
          toast.error(t('settings.notSaved'), { description: String(err) });
          return;
        }
      }
      const prefs = useViewPreferences.getState();
      if (viewMode !== undefined) prefs.setViewMode(viewMode);
      if (density !== undefined) prefs.setDensity(density);
      if (singleDetails !== undefined) prefs.setSingleDetails(singleDetails);
      if (groupByPackage !== undefined) prefs.setGroupByPackage(groupByPackage);
      if (createPackageSubfolder !== undefined) prefs.setCreatePackageSubfolder(createPackageSubfolder);
      if (saveArchivePasswords !== undefined) prefs.setSaveArchivePasswords(saveArchivePasswords);
      if (askArchivePassword !== undefined) prefs.setAskArchivePassword(askArchivePassword);
      updateSettings(next);
      
      // Save category paths
      categoryPaths.forEach((path, categoryId) => {
        const category = categories.get(categoryId);
        if (category && path !== (category.customPath || '')) {
          updateCategory(categoryId, { customPath: path || undefined });
        }
      });
      
      setHasChanges(false);
      setShowSettingsDialog(false);
    } catch (err) {
      console.error('Failed to save settings:', err);
    } finally {
      setIsSaving(false);
    }
  }, [localSettings, categoryPaths, categories, updateSettings, updateCategory, setShowSettingsDialog, t,
    extractionPolicy, viewMode, density, singleDetails, groupByPackage, createPackageSubfolder,
    saveArchivePasswords, askArchivePassword]);

  const handleClose = () => {
    setShowSettingsDialog(false);
    setActiveTab('general');
    setLocalSettings(settings);
    setHasChanges(false);
  };

  const renderTabContent = () => {
    switch (activeTab) {
      case 'downloads':
        return (
          <div className="space-y-6">
            <div className="space-y-4">
              <h3 className="text-sm font-medium flex items-center gap-2">
                <Folder className="h-4 w-4" />
                {t('settings.defaultLocation')}
              </h3>
              <div className="pl-6 space-y-2">
                <div className="flex gap-2">
                  <Input
                    value={localSettings.default_download_path}
                    onChange={(e) =>
                      handleChange('default_download_path', e.target.value)
                    }
                    placeholder={t('settings.defaultPathPlaceholder')}
                    className="flex-1"
                  />
                  <Button
                    type="button"
                    variant="outline"
                    size="icon"
                    onClick={async () => {
                      const selected = await open({
                        directory: true,
                        multiple: false,
                        title: t('settings.selectDefaultLocationTitle'),
                      });
                      if (selected && typeof selected === 'string') {
                        handleChange('default_download_path', selected);
                      }
                    }}
                  >
                    <FolderOpen className="h-4 w-4" />
                  </Button>
                </div>
                <div className="flex items-center justify-between">
                  <Label htmlFor="rememberPath" className="cursor-pointer">
                    {t('settings.rememberLastPath')}
                  </Label>
                  <Switch
                    id="rememberPath"
                    checked={localSettings.remember_last_path}
                    onCheckedChange={(checked: boolean) =>
                      handleChange('remember_last_path', checked)
                    }
                  />
                </div>
                <SettingRow
                  label={t('settings.deletePermanently.label')}
                  hint={t('settings.deletePermanently.hint', { bin: t(recycleBinKey) })}
                  htmlFor="deletePermanently"
                >
                  <Switch
                    id="deletePermanently"
                    checked={localSettings.delete_permanently ?? false}
                    onCheckedChange={(checked: boolean) => handleChange('delete_permanently', checked)}
                  />
                </SettingRow>
              </div>
            </div>

            <div className="space-y-4">
              <h3 className="text-sm font-medium flex items-center gap-2">
                <Gauge className="h-4 w-4" />
                {t('settings.performance')}
              </h3>
              <div className="pl-6 space-y-4">
                <div className="space-y-2">
                  <Label htmlFor="maxConcurrent">
                    {t('settings.maxConcurrent')}
                  </Label>
                  <Input
                    id="maxConcurrent"
                    type="number"
                    min={1}
                    max={10}
                    value={localSettings.max_concurrent_downloads}
                    onChange={(e) =>
                      handleChange(
                        'max_concurrent_downloads',
                        parseInt(e.target.value) || 1
                      )
                    }
                    className="w-24"
                  />
                </div>
                <div className="space-y-2">
                  <Label htmlFor="segments">{t('settings.defaultSegments')}</Label>
                  <Input
                    id="segments"
                    type="number"
                    min={1}
                    max={16}
                    value={localSettings.default_segments}
                    onChange={(e) =>
                      handleChange(
                        'default_segments',
                        parseInt(e.target.value) || 1
                      )
                    }
                    className="w-24"
                  />
                </div>
                <div className="space-y-2">
                  <div className="flex items-center justify-between gap-3">
                    <Label htmlFor="data-saver">Pause downloads on metered connections</Label>
                    <Switch id="data-saver" checked={!!localSettings.data_saver}
                      onCheckedChange={(value) => handleChange('data_saver', value)} />
                  </div>
                  <Label htmlFor="speedLimit">
                    {t('settings.speedLimitLabel')}
                  </Label>
                  <div className="flex items-center gap-2">
                    <Input
                      id="speedLimit"
                      type="number"
                      min={0}
                      value={localSettings.global_speed_limit ? Math.round(localSettings.global_speed_limit / 1024) : 0}
                      onChange={(e) => {
                        const kbps = parseInt(e.target.value) || 0;
                        handleChange('global_speed_limit', kbps > 0 ? kbps * 1024 : null);
                      }}
                      className="w-32"
                    />
                    <span className="text-sm text-muted-foreground">{t('settings.speedLimitUnit')}</span>
                  </div>
                  <p className="text-xs text-muted-foreground">
                    {t('settings.speedLimitCurrent', {
                      current: localSettings.global_speed_limit
                        ? `${Math.round(localSettings.global_speed_limit / 1024)} ${t('settings.speedLimitUnit')}`
                        : t('settings.unlimited'),
                    })}
                  </p>
                </div>
              </div>
            </div>

            <div className="space-y-4">
              <h3 className="text-sm font-medium flex items-center gap-2">
                <RotateCcw className="h-4 w-4" />
                {t('settings.retrySettings')}
              </h3>
              <div className="pl-6 space-y-4">
                <div className="space-y-2">
                  <Label htmlFor="maxRetries">
                    {t('settings.maxRetries')}
                  </Label>
                  <Input
                    id="maxRetries"
                    type="number"
                    min={0}
                    max={20}
                    value={localSettings.max_retries}
                    onChange={(e) =>
                      handleChange(
                        'max_retries',
                        parseInt(e.target.value) || 0
                      )
                    }
                    className="w-24"
                  />
                  <p className="text-xs text-muted-foreground">
                    {t('settings.maxRetriesHint')}
                  </p>
                </div>
                <div className="space-y-2">
                  <Label htmlFor="retryDelay">
                    {t('settings.retryDelay')}
                  </Label>
                  <Input
                    id="retryDelay"
                    type="number"
                    min={1}
                    max={300}
                    value={localSettings.retry_delay_seconds}
                    onChange={(e) =>
                      handleChange(
                        'retry_delay_seconds',
                        parseInt(e.target.value) || 30
                      )
                    }
                    className="w-24"
                  />
                  <p className="text-xs text-muted-foreground">
                    {t('settings.retryDelayHint')}
                  </p>
                </div>
              </div>
            </div>

            <div className="space-y-4">
              <h3 className="text-sm font-medium flex items-center gap-2">
                <Cable className="h-4 w-4" />
                {t('settings.connections.title')}
              </h3>
              <div className="pl-6 grid gap-4 sm:grid-cols-2">
                {(
                  [
                    ['max_per_host', 'perHost', 8],
                    ['max_total', 'total', 32],
                  ] as const
                ).map(([key, label, fallback]) => (
                  <div key={key} className="space-y-2">
                    <Label htmlFor={`connections-${key}`}>{t(`settings.connections.${label}`)}</Label>
                    <Input
                      id={`connections-${key}`}
                      type="number"
                      min={0}
                      max={256}
                      value={localSettings.connection_limits?.[key] ?? fallback}
                      onChange={(e) =>
                        handleChange('connection_limits', {
                          max_total: localSettings.connection_limits?.max_total ?? 32,
                          max_per_host: localSettings.connection_limits?.max_per_host ?? 8,
                          [key]: Math.max(0, Math.min(256, parseInt(e.target.value) || 0)),
                        })
                      }
                      className="w-24"
                    />
                  </div>
                ))}
                <p className="text-xs text-muted-foreground sm:col-span-2">
                  {t('settings.connections.hint')}
                </p>
              </div>
            </div>

            <div className="space-y-4">
              <h3 className="text-sm font-medium flex items-center gap-2">
                <HardDrive className="h-4 w-4" />
                {t('settings.tempStorage.title')}
              </h3>
              <p className="pl-6 text-xs text-muted-foreground">
                {t('settings.tempStorage.description')}
              </p>
              <div className="pl-6 space-y-3">
                <div className="grid gap-2">
                  {[
                    { value: 'auto', label: t('settings.tempStorage.auto.label'), description: t('settings.tempStorage.auto.desc') },
                    { value: 'appdata', label: t('settings.tempStorage.appdata.label'), description: t('settings.tempStorage.appdata.desc') },
                    { value: 'destination', label: t('settings.tempStorage.destination.label'), description: t('settings.tempStorage.destination.desc') },
                    { value: 'custom', label: t('settings.tempStorage.custom.label'), description: t('settings.tempStorage.custom.desc') },
                  ].map((option) => {
                    const currentMode = localSettings.temp_storage?.mode || 'auto';
                    const selected = currentMode === option.value;
                    return (
                      <div
                        key={option.value}
                        className={`flex items-start gap-3 p-3 rounded-lg border cursor-pointer transition-colors ${
                          selected
                            ? 'border-primary bg-primary/5'
                            : 'border-border hover:border-muted-foreground/50'
                        }`}
                        onClick={() => {
                          handleChange('temp_storage', {
                            ...localSettings.temp_storage,
                            mode: option.value as NonNullable<SettingsType['temp_storage']>['mode'],
                          });
                        }}
                      >
                        <div className={`mt-0.5 h-4 w-4 rounded-full border-2 flex items-center justify-center ${
                          selected ? 'border-primary' : 'border-muted-foreground/50'
                        }`}>
                          {selected && <div className="h-2 w-2 rounded-full bg-primary" />}
                        </div>
                        <div className="flex-1">
                          <p className="font-medium text-sm">{option.label}</p>
                          <p className="text-xs text-muted-foreground">{option.description}</p>
                        </div>
                      </div>
                    );
                  })}
                </div>

                {localSettings.temp_storage?.mode === 'custom' && (
                  <div className="space-y-2">
                    <Label htmlFor="tempCustomPath">
                      {t('settings.tempStorage.customFolder')}
                    </Label>
                    <div className="flex gap-2">
                      <Input
                        id="tempCustomPath"
                        value={localSettings.temp_storage?.custom_path || ''}
                        onChange={(e) =>
                          handleChange('temp_storage', {
                            ...localSettings.temp_storage,
                            mode: 'custom',
                            custom_path: e.target.value || null,
                          })
                        }
                        placeholder={t('settings.tempStorage.customPlaceholder')}
                        className="flex-1"
                      />
                      <Button
                        type="button"
                        variant="outline"
                        size="icon"
                        onClick={async () => {
                          const selected = await open({
                            directory: true,
                            multiple: false,
                            title: t('settings.tempStorage.selectCustomTitle'),
                            defaultPath: localSettings.temp_storage?.custom_path || undefined,
                          });
                          if (selected && typeof selected === 'string') {
                            handleChange('temp_storage', {
                              ...localSettings.temp_storage,
                              mode: 'custom',
                              custom_path: selected,
                            });
                          }
                        }}
                      >
                        <FolderOpen className="h-4 w-4" />
                      </Button>
                    </div>
                  </div>
                )}
              </div>
            </div>
          </div>
        );

      case 'general':
        return (
          <div className="space-y-4">
            {/* Language */}
            <div className="space-y-4">
              <h3 className="text-sm font-medium flex items-center gap-2">
                <Palette className="h-4 w-4" />
                {t('settings.appearanceTitle')}
              </h3>
              <SettingRow label={t('settings.language')} hint={t('settings.languageHint')} labelId="settingsLanguageLabel">
                <Select
                  value={localSettings.language || 'en'}
                  onValueChange={(code) => handleChange('language', code)}
                >
                  <SelectTrigger className="w-52" aria-labelledby="settingsLanguageLabel">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {LOCALES.map((l) => (
                      <SelectItem key={l.code} value={l.code}>
                        {l.nativeName}
                        {l.name !== l.nativeName ? ` (${l.name})` : ''}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </SettingRow>
              <SettingRow
                label={t('settings.font')}
                hint={t('settings.fontHint')}
                labelId="settingsFontLabel"
              >
                <Select
                  value={localSettings.font ?? FONT_AUTO}
                  onValueChange={(value) => handleChange('font', value === FONT_AUTO ? null : value)}
                >
                  <SelectTrigger className="w-52" aria-labelledby="settingsFontLabel">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value={FONT_AUTO}>{t('settings.fontAuto')}</SelectItem>
                    {FONTS.map((f) => (
                      <SelectItem key={f.key} value={f.key} style={{ fontFamily: f.stack }}>
                        {f.label}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </SettingRow>
              <SettingRow label={t('settings.theme')} hint={t('settings.themeHint')} labelId="settingsThemeLabel">
                <Select value={localSettings.theme} onValueChange={(value) => handleChange('theme', value as Theme)}>
                  <SelectTrigger className="w-52" aria-labelledby="settingsThemeLabel">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {([
                      ['light', Sun, t('settings.themeLight')],
                      ['dark', Moon, t('settings.themeDark')],
                      ['system', Monitor, t('settings.themeSystem')],
                    ] as const).map(([value, Icon, label]) => (
                      <SelectItem key={value} value={value}>
                        <span className="flex items-center gap-2">
                          <Icon className="h-4 w-4 text-muted-foreground" />
                          {label}
                        </span>
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </SettingRow>
            </div>

            {/* View */}
            <div className="space-y-4">
              <h3 className="text-sm font-medium flex items-center gap-2">
                <LayoutList className="h-4 w-4" />
                {t('settings.listTitle')}
              </h3>
              <SettingRow label={t('detailedView.viewMode')} labelId="settingsViewModeLabel">
                <Select value={viewMode ?? preferences.viewMode} onValueChange={(value) => setViewMode(value as ViewMode)}>
                  <SelectTrigger className="w-52" aria-labelledby="settingsViewModeLabel">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="list">{t('detailedView.list')}</SelectItem>
                    <SelectItem value="detailed">{t('detailedView.detailed')}</SelectItem>
                  </SelectContent>
                </Select>
              </SettingRow>
              <SettingRow label={t('detailedView.rowDensity')} hint={t('detailedView.rowDensityHint')} labelId="settingsDensityLabel">
                <Select value={density ?? preferences.density} onValueChange={(value) => setDensity(value as Density)}>
                  <SelectTrigger className="w-52" aria-labelledby="settingsDensityLabel">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="comfortable">{t('detailedView.comfortable')}</SelectItem>
                    <SelectItem value="compact">{t('detailedView.compact')}</SelectItem>
                  </SelectContent>
                </Select>
              </SettingRow>
              <SettingRow label={t('detailedView.singleDetails')} hint={t('detailedView.singleDetailsHint')} htmlFor="settingsSingleDetails">
                <Switch id="settingsSingleDetails" checked={singleDetails ?? preferences.singleDetails} onCheckedChange={setSingleDetails} />
              </SettingRow>
            </div>

            {/* System */}
            <div className="space-y-4">
              <h3 className="text-sm font-medium flex items-center gap-2">
                <Monitor className="h-4 w-4" />
                {t('settings.system')}
              </h3>
              <SettingRow label={t('settings.startOnBoot.label')} hint={t('settings.startOnBoot.hint')} htmlFor="startOnBoot">
                <Switch
                  id="startOnBoot"
                  checked={localSettings.start_on_boot}
                  onCheckedChange={(checked: boolean) => handleChange('start_on_boot', checked)}
                />
              </SettingRow>
              <SettingRow
                label={t('settings.startHidden.label')}
                hint={t('settings.startHidden.hint')}
                htmlFor="startHidden"
                nested
                disabled={!localSettings.start_on_boot}
              >
                <Switch
                  id="startHidden"
                  checked={localSettings.start_hidden}
                  disabled={!localSettings.start_on_boot}
                  onCheckedChange={(checked: boolean) => handleChange('start_hidden', checked)}
                />
              </SettingRow>
              <SettingRow label={t('settings.minimizeToTray.label')} hint={t('settings.minimizeToTray.hint')} htmlFor="minimizeToTray">
                <Switch
                  id="minimizeToTray"
                  checked={localSettings.minimize_to_tray}
                  onCheckedChange={(checked: boolean) => handleChange('minimize_to_tray', checked)}
                />
              </SettingRow>
            </div>

            {/* Sleep: keeping awake is Windows-only; the finish action works everywhere. */}
            <div className="space-y-4">
              <h3 className="text-sm font-medium flex items-center gap-2">
                <Coffee className="h-4 w-4" />
                {t('settings.sleep')}
              </h3>
              {keepAwakeSupported && (<>
                <SettingRow label={t('settings.keepAwake.label')} hint={t('settings.keepAwake.hint')} htmlFor="keepAwake">
                  <Switch
                    id="keepAwake"
                    checked={localSettings.keep_awake}
                    onCheckedChange={(checked: boolean) => handleChange('keep_awake', checked)}
                  />
                </SettingRow>
                <SettingRow
                  label={t('settings.keepAwakeOnBattery.label')}
                  hint={t('settings.keepAwakeOnBattery.hint')}
                  htmlFor="keepAwakeOnBattery"
                  nested
                  disabled={!localSettings.keep_awake}
                >
                  <Switch
                    id="keepAwakeOnBattery"
                    checked={localSettings.keep_awake_on_battery}
                    disabled={!localSettings.keep_awake}
                    onCheckedChange={(checked: boolean) => handleChange('keep_awake_on_battery', checked)}
                  />
                </SettingRow>
              </>)}
              <AfterDownloadsSetting
                value={localSettings.after_downloads_action ?? 'none'}
                onChange={(v) => handleChange('after_downloads_action', v)}
              />
            </div>

            {/* Updates: the Microsoft Store updates its own installs. */}
            {canCheckForUpdates && (
              <div className="space-y-4">
                <h3 className="text-sm font-medium flex items-center gap-2">
                  <RefreshCw className="h-4 w-4" />
                  {t('settings.updates')}
                </h3>
                <SettingRow label={t('settings.autoCheckUpdates.label')} hint={t('settings.autoCheckUpdates.hint')} htmlFor="autoCheckUpdates">
                  <Switch
                    id="autoCheckUpdates"
                    checked={localSettings.auto_check_updates}
                    onCheckedChange={(checked: boolean) => handleChange('auto_check_updates', checked)}
                  />
                </SettingRow>
                <div className="flex flex-wrap items-center gap-3">
                  <Button variant="outline" size="sm" disabled={isCheckingUpdate} onClick={() => void handleCheckForUpdates()}>
                    <RefreshCw className={`me-2 h-4 w-4 ${isCheckingUpdate ? 'animate-spin' : ''}`} />
                    {t(isCheckingUpdate ? 'about.checking' : 'about.checkUpdates')}
                  </Button>
                  {!isCheckingUpdate && updateResult && (
                    <p role="status" className="text-sm text-muted-foreground">
                      {!updateResult.latestVersion
                        ? t('settings.updateCheckFailed')
                        : updateResult.hasUpdate
                          ? t('about.newVersion', { version: updateResult.latestVersion })
                          : t('about.upToDate')}
                    </p>
                  )}
                  {!isCheckingUpdate && updateResult?.hasUpdate && updateResult.releaseUrl && (
                    <Button variant="link" size="sm" onClick={() => {
                      const url = updateResult.releaseUrl;
                      if (!url) return;
                      if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
                        void openUrl(url).catch(() => toast.error(t('settings.updateCheckFailed')));
                      } else {
                        window.open(url, '_blank', 'noopener,noreferrer');
                      }
                    }}>
                      {t('about.downloadUpdate')}
                    </Button>
                  )}
                </div>
              </div>
            )}
          </div>
        );

      case 'packages':
        return (
          <div className="space-y-6">
            <div className="space-y-4">
              <h3 className="flex items-center gap-2 text-sm font-medium">
                <PackageOpen className="h-4 w-4" />
                {t('packages.title')}
              </h3>
              <div className="space-y-3 pl-6">
                <div className="flex items-center justify-between gap-3">
                  <Label htmlFor="defaultPackageSubfolder">{t('packages.defaultSubfolder')}</Label>
                  <Switch id="defaultPackageSubfolder" checked={createPackageSubfolder ?? preferences.createPackageSubfolder} onCheckedChange={setCreatePackageSubfolder} />
                </div>
                <div className="flex items-center justify-between gap-3">
                  <Label htmlFor="settingsGroupByPackage">{t('packages.groupByPackage')}</Label>
                  <Switch id="settingsGroupByPackage" checked={groupByPackage ?? preferences.groupByPackage} onCheckedChange={setGroupByPackage} />
                </div>
              </div>
            </div>
            <Separator />
            <div className="space-y-4">
              <h3 className="flex items-center gap-2 text-sm font-medium">
                <Archive className="h-4 w-4" />
                {t('extraction.policy.title')}
              </h3>
              <div className="pl-6 text-sm">
                <ExtractionPolicyForm compact draft={{ policy: extractionPolicy ?? savedExtractionPolicy, onChange: setExtractionPolicy }} />
              </div>
            </div>
            <Separator />
            <div className="space-y-4">
              <h3 className="flex items-center gap-2 text-sm font-medium">
                <KeyRound className="h-4 w-4" />
                {t('archivePasswords.title')}
              </h3>
              <div className="space-y-4 ps-6">
                <div className="flex items-center justify-between gap-3">
                  <Label htmlFor="saveArchivePasswords">{t('archivePasswords.saveEntered')}</Label>
                  <Switch id="saveArchivePasswords" checked={saveArchivePasswords ?? preferences.saveArchivePasswords} onCheckedChange={setSaveArchivePasswords} />
                </div>
                <div className="flex items-center justify-between gap-3">
                  <Label htmlFor="askArchivePassword">{t('archivePasswords.askWhenNeeded')}</Label>
                  <Switch id="askArchivePassword" checked={askArchivePassword ?? preferences.askArchivePassword} onCheckedChange={setAskArchivePassword} />
                </div>
                <ArchivePasswords />
              </div>
            </div>
          </div>
        );

      case 'categories':
        return (
          <div className="space-y-6">
            <div className="space-y-4">
              <div className="flex items-center justify-between">
                <h3 className="text-sm font-medium flex items-center gap-2">
                  <Tag className="h-4 w-4" />
                  {t('settings.categoriesTitle')}
                </h3>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={() => {
                    setEditingCategory(null);
                    setShowCategoryDialog(true);
                  }}
                >
                  <Plus className="h-4 w-4 mr-1" />
                  {t('settings.newCategory')}
                </Button>
              </div>
              <p className="text-sm text-muted-foreground">
                {t('settings.categoriesDesc')}
              </p>
              <div className="space-y-3">
                {Array.from(categories.values()).map((category) => {
                  const IconComponent = getIconComponent(category.icon);
                  const currentPath = categoryPaths.get(category.id) || '';
                  return (
                    <div key={category.id} className="space-y-2 p-4 border rounded-lg">
                      <div className="flex items-center gap-2">
                        <div
                          className="h-8 w-8 rounded flex items-center justify-center"
                          style={{ backgroundColor: `color-mix(in srgb, ${appColor(category.color)} 12%, transparent)` }}
                        >
                          <IconComponent className="h-5 w-5" style={{ color: appColor(category.color) }} />
                        </div>
                        <div className="flex-1 min-w-0">
                          <span className="font-medium">{translateCategoryName(category.name)}</span>
                          <p className="text-xs text-muted-foreground truncate">
                            {category.extensions.length > 0
                              ? category.extensions.slice(0, 8).join(', ') + (category.extensions.length > 8 ? '...' : '')
                              : t('settings.noExtensions')}
                          </p>
                        </div>
                        <div className="flex items-center gap-1">
                          <Button
                            type="button"
                            variant="ghost"
                            size="icon"
                            onClick={() => {
                              setEditingCategory(category);
                              setShowCategoryDialog(true);
                            }}
                            title={t('settings.editCategory')}
                          >
                            <Pencil className="h-4 w-4" />
                          </Button>
                          <Button
                            type="button"
                            variant="ghost"
                            size="icon"
                            onClick={() => {
                              if (confirm(t('settings.deleteCategoryConfirm', { name: translateCategoryName(category.name) }))) {
                                removeCategory(category.id);
                              }
                            }}
                            title={t('settings.deleteCategory')}
                            className="text-destructive hover:text-destructive"
                          >
                            <Trash2 className="h-4 w-4" />
                          </Button>
                        </div>
                      </div>
                      <Separator />
                      <div className="space-y-1">
                        <Label className="text-xs text-muted-foreground">{t('settings.categoryDownloadPath')}</Label>
                        <div className="flex gap-2">
                          <Input
                            value={currentPath}
                            onChange={(e) => handleCategoryPathChange(category.id, e.target.value)}
                            placeholder={t('settings.categoryPathPlaceholder')}
                            className="flex-1 text-sm h-8"
                          />
                          <Button
                            type="button"
                            variant="outline"
                            size="icon"
                            className="h-8 w-8"
                            onClick={() => handleBrowseCategoryPath(category.id, currentPath)}
                          >
                            <FolderOpen className="h-3.5 w-3.5" />
                          </Button>
                          {currentPath && (
                            <Button
                              type="button"
                              variant="ghost"
                              size="icon"
                              className="h-8 w-8"
                              onClick={() => handleCategoryPathChange(category.id, '')}
                              title={t('settings.resetToDefault')}
                            >
                              <RotateCcw className="h-3.5 w-3.5" />
                            </Button>
                          )}
                        </div>
                      </div>
                    </div>
                  );
                })}
                {categories.size === 0 && (
                  <div className="text-center py-8 text-muted-foreground">
                    <Tag className="h-8 w-8 mx-auto mb-2 opacity-50" />
                    <p>{t('settings.noCategoriesTitle')}</p>
                    <p className="text-xs">{t('settings.noCategoriesHint')}</p>
                  </div>
                )}
              </div>
            </div>
          </div>
        );

      case 'notifications':
        return (
          <div className="space-y-6">
            <div className="space-y-4">
              <h3 className="text-sm font-medium flex items-center gap-2">
                <Bell className="h-4 w-4" />
                {t('settings.notificationSettings')}
              </h3>
              <div className="pl-6 space-y-4">
                <div className="flex items-center justify-between">
                  <div className="space-y-0.5">
                    <Label htmlFor="notifyOnComplete" className="cursor-pointer">
                      {t('settings.notifyComplete.label')}
                    </Label>
                    <p className="text-xs text-muted-foreground">
                      {t('settings.notifyComplete.hint')}
                    </p>
                  </div>
                  <Switch
                    id="notifyOnComplete"
                    checked={localSettings.notify_on_complete}
                    onCheckedChange={(checked: boolean) =>
                      handleChange('notify_on_complete', checked)
                    }
                  />
                </div>
                <div className="flex items-center justify-between">
                  <div className="space-y-0.5">
                    <Label htmlFor="notifyOnError" className="cursor-pointer">
                      {t('settings.notifyFailed.label')}
                    </Label>
                    <p className="text-xs text-muted-foreground">
                      {t('settings.notifyFailed.hint')}
                    </p>
                  </div>
                  <Switch
                    id="notifyOnError"
                    checked={localSettings.notify_on_error}
                    onCheckedChange={(checked: boolean) =>
                      handleChange('notify_on_error', checked)
                    }
                  />
                </div>
                <div className="flex items-center justify-between">
                  <div className="space-y-0.5">
                    <Label htmlFor="notifySound" className="cursor-pointer">
                      {t('settings.notifySound.label')}
                    </Label>
                    <p className="text-xs text-muted-foreground">
                      {t('settings.notifySound.hint')}
                    </p>
                  </div>
                  <Switch
                    id="notifySound"
                    checked={localSettings.notify_sound}
                    onCheckedChange={(checked: boolean) =>
                      handleChange('notify_sound', checked)
                    }
                  />
                </div>
              </div>
            </div>

            <Separator />

            <div className="space-y-4">
              <h3 className="text-sm font-medium flex items-center gap-2">
                <MessageSquare className="h-4 w-4" />
                {t('settings.inAppToasts')}
              </h3>
              <p className="text-xs text-muted-foreground">
                {t('settings.inAppToastsDesc')}
              </p>
              <div className="pl-6 space-y-4">
                <div className="flex items-center justify-between">
                  <div className="space-y-0.5">
                    <Label htmlFor="toastShowSuccess" className="cursor-pointer">
                      {t('settings.toastSuccess.label')}
                    </Label>
                    <p className="text-xs text-muted-foreground">
                      {t('settings.toastSuccess.hint')}
                    </p>
                  </div>
                  <Switch
                    id="toastShowSuccess"
                    checked={localSettings.toast_show_success}
                    onCheckedChange={(checked: boolean) =>
                      handleChange('toast_show_success', checked)
                    }
                  />
                </div>
                <div className="flex items-center justify-between">
                  <div className="space-y-0.5">
                    <Label htmlFor="toastShowError" className="cursor-pointer">
                      {t('settings.toastError.label')}
                    </Label>
                    <p className="text-xs text-muted-foreground">
                      {t('settings.toastError.hint')}
                    </p>
                  </div>
                  <Switch
                    id="toastShowError"
                    checked={localSettings.toast_show_error}
                    onCheckedChange={(checked: boolean) =>
                      handleChange('toast_show_error', checked)
                    }
                  />
                </div>
                <div className="flex items-center justify-between">
                  <div className="space-y-0.5">
                    <Label htmlFor="toastShowInfo" className="cursor-pointer">
                      {t('settings.toastInfo.label')}
                    </Label>
                    <p className="text-xs text-muted-foreground">
                      {t('settings.toastInfo.hint')}
                    </p>
                  </div>
                  <Switch
                    id="toastShowInfo"
                    checked={localSettings.toast_show_info}
                    onCheckedChange={(checked: boolean) =>
                      handleChange('toast_show_info', checked)
                    }
                  />
                </div>
              </div>
            </div>

          </div>
        );

      case 'dependencies':
        return <Dependencies settings={localSettings} onChange={handleChange} />;

      case 'extensions':
        return (
          <div className="space-y-6">
            <div className="space-y-3">
              <h3 className="text-sm font-medium flex items-center gap-2">
                <Cable className="h-4 w-4" />
                {t('integration.title')}
              </h3>
              <BrowserIntegrationStatus configuredPort={localSettings.browser_integration_port} />
            </div>

            <Separator />

            <div className="space-y-4">
              <h3 className="text-sm font-medium flex items-center gap-2">
                <Network className="h-4 w-4" />
                {t('settings.integrationSettings')}
              </h3>
              <div className="pl-6 space-y-4">
                <div className="space-y-2">
                  <Label htmlFor="browserPort">{t('settings.integrationPort')}</Label>
                  <div className="flex items-center gap-2">
                    <Input
                      id="browserPort"
                      type="number"
                      min={1024}
                      max={65535}
                      value={localSettings.browser_integration_port}
                      onChange={(e) =>
                        handleChange(
                          'browser_integration_port',
                          parseInt(e.target.value) || 7899
                        )
                      }
                      className="w-32"
                    />
                    <span className="text-sm text-muted-foreground">{t('settings.integrationPortDefault')}</span>
                  </div>
                  <p className="text-xs text-muted-foreground">
                    {t('settings.integrationPortHint')}
                  </p>
                </div>
                <BrowserPairing />
              </div>
            </div>

            <Separator />

            <div className="space-y-3">
              <h3 className="text-sm font-medium flex items-center gap-2">
                <Layers className="h-4 w-4" />
                {t('settings.browserExtensions')}
              </h3>
              <BrowserSetup />
              <p className="text-xs text-muted-foreground">{t('integration.install.tested')}</p>
              <p className="text-xs text-muted-foreground">{t('integration.install.rulesHint')}</p>
            </div>
          </div>
        );

      case 'torrents':
        return <TorrentSettings value={localSettings.torrent} onChange={(v) => handleChange('torrent', v)} />;

      case 'proxy':
        return (
          <div className="space-y-6">
            <div className="space-y-4">
              <h3 className="text-sm font-medium flex items-center gap-2">
                <Network className="h-4 w-4" />
                {t('settings.proxyConfiguration')}
              </h3>
              <p className="text-sm text-muted-foreground">
                {t('settings.proxyConfigDesc')}
              </p>
              <p className="text-xs text-muted-foreground">{t('settings.proxyTorrentsHint')}</p>

              {/* Proxy Mode Selection */}
              <div className="space-y-3">
                <Label>{t('settings.proxyMode')}</Label>
                <div className="grid gap-2">
                  {[
                    { value: 'system', label: t('settings.proxySystem.label'), description: t('settings.proxySystem.desc') },
                    { value: 'none', label: t('settings.proxyNone.label'), description: t('settings.proxyNone.desc') },
                    { value: 'manual', label: t('settings.proxyManual.label'), description: t('settings.proxyManual.desc') },
                  ].map((option) => (
                    <div
                      key={option.value}
                      className={`flex items-start gap-3 p-3 rounded-lg border cursor-pointer transition-colors ${
                        (localSettings.proxy?.mode || 'system') === option.value
                          ? 'border-primary bg-primary/5'
                          : 'border-border hover:border-muted-foreground/50'
                      }`}
                      onClick={() => {
                        const newProxy = { 
                          ...localSettings.proxy, 
                          mode: option.value 
                        };
                        handleChange('proxy', newProxy as ProxySettings);
                      }}
                    >
                      <div className={`mt-0.5 h-4 w-4 rounded-full border-2 flex items-center justify-center ${
                        (localSettings.proxy?.mode || 'system') === option.value
                          ? 'border-primary'
                          : 'border-muted-foreground/50'
                      }`}>
                        {(localSettings.proxy?.mode || 'system') === option.value && (
                          <div className="h-2 w-2 rounded-full bg-primary" />
                        )}
                      </div>
                      <div className="flex-1">
                        <p className="font-medium text-sm">{option.label}</p>
                        <p className="text-xs text-muted-foreground">{option.description}</p>
                      </div>
                    </div>
                  ))}
                </div>
              </div>

              {/* Manual Proxy Settings */}
              {localSettings.proxy?.mode === 'manual' && (
                <div className="space-y-4 pl-4 border-l-2 border-primary/30">
                  <div className="space-y-2">
                    <Label htmlFor="httpProxy">{t('settings.httpProxy')}</Label>
                    <Input
                      id="httpProxy"
                      type="text"
                      placeholder={t('settings.proxyExamplePlaceholder')}
                      value={localSettings.proxy?.http_proxy || ''}
                      onChange={(e) => {
                        const newProxy = {
                          ...localSettings.proxy,
                          http_proxy: e.target.value || undefined,
                        };
                        handleChange('proxy', newProxy as ProxySettings);
                      }}
                    />
                    <p className="text-xs text-muted-foreground">
                      {t('settings.httpProxyHint')}
                    </p>
                  </div>

                  <div className="space-y-2">
                    <Label htmlFor="httpsProxy">{t('settings.httpsProxy')}</Label>
                    <Input
                      id="httpsProxy"
                      type="text"
                      placeholder={t('settings.proxyExamplePlaceholder')}
                      value={localSettings.proxy?.https_proxy || ''}
                      onChange={(e) => {
                        const newProxy = {
                          ...localSettings.proxy,
                          https_proxy: e.target.value || undefined,
                        };
                        handleChange('proxy', newProxy as ProxySettings);
                      }}
                    />
                    <p className="text-xs text-muted-foreground">
                      {t('settings.httpsProxyHint')}
                    </p>
                  </div>

                  <Separator />

                  <div className="space-y-2">
                    <Label htmlFor="noProxy">{t('settings.bypassProxy')}</Label>
                    <Input
                      id="noProxy"
                      type="text"
                      placeholder={t('settings.bypassProxyPlaceholder')}
                      value={localSettings.proxy?.no_proxy || ''}
                      onChange={(e) => {
                        const newProxy = {
                          ...localSettings.proxy,
                          no_proxy: e.target.value || undefined,
                        };
                        handleChange('proxy', newProxy as ProxySettings);
                      }}
                    />
                    <p className="text-xs text-muted-foreground">
                      {t('settings.bypassProxyHint')}
                    </p>
                  </div>

                  <Separator />

                  <div className="space-y-4">
                    <h4 className="text-sm font-medium">{t('settings.proxyAuth')}</h4>
                    <div className="grid grid-cols-2 gap-4">
                      <div className="space-y-2">
                        <Label htmlFor="proxyUsername">{t('settings.username')}</Label>
                        <Input
                          id="proxyUsername"
                          type="text"
                          placeholder={t('settings.usernamePlaceholder')}
                          value={localSettings.proxy?.username || ''}
                          onChange={(e) => {
                            const newProxy = {
                              ...localSettings.proxy,
                              username: e.target.value || undefined,
                            };
                            handleChange('proxy', newProxy as ProxySettings);
                          }}
                        />
                      </div>
                      <div className="space-y-2">
                        <Label htmlFor="proxyPassword">{t('settings.password')}</Label>
                        <Input
                          id="proxyPassword"
                          type="password"
                          placeholder={t('settings.passwordPlaceholder')}
                          value={localSettings.proxy?.password || ''}
                          onChange={(e) => {
                            const newProxy = {
                              ...localSettings.proxy,
                              password: e.target.value || undefined,
                            };
                            handleChange('proxy', newProxy as ProxySettings);
                          }}
                        />
                      </div>
                    </div>
                  </div>
                </div>
              )}
            </div>
            <NetworkAdapterSetting
              value={localSettings.network_adapter ?? null}
              onChange={(v) => handleChange('network_adapter', v)}
            />
          </div>
        );

      case 'advanced':
        return (
          <div className="space-y-6">
            <div className="space-y-4">
              <h3 className="text-sm font-medium flex items-center gap-2">
                <Info className="h-4 w-4" />
                {t('settings.developerOptions')}
              </h3>
              <div className="pl-6 space-y-3">
                <div className="flex items-center justify-between">
                  <div className="space-y-0.5">
                    <Label htmlFor="devMode" className="cursor-pointer">
                      {t('settings.devMode.label')}
                    </Label>
                    <p className="text-xs text-muted-foreground">
                      {t('settings.devMode.hint')}
                    </p>
                  </div>
                  <Switch
                    id="devMode"
                    checked={localSettings.dev_mode}
                    onCheckedChange={(checked: boolean) =>
                      handleChange('dev_mode', checked)
                    }
                  />
                </div>
                
                {/* Console Log Limits - only show when dev mode is enabled */}
                {localSettings.dev_mode && (
                  <div className="pt-4 mt-4 border-t space-y-3">
                    <Label className="text-xs text-muted-foreground">{t('settings.consoleLogLimits')}</Label>
                    <div className="grid grid-cols-2 gap-3">
                      <div className="flex items-center gap-2">
                        <Label htmlFor="logLimitInfo" className="text-xs w-12">{t('settings.logInfo')}</Label>
                        <Input
                          id="logLimitInfo"
                          type="number"
                          min={10}
                          max={1000}
                          value={consoleLogLimits.info}
                          onChange={(e) => setConsoleLogLimits({ info: parseInt(e.target.value) || 100 })}
                          className="h-7 text-xs"
                        />
                      </div>
                      <div className="flex items-center gap-2">
                        <Label htmlFor="logLimitWarn" className="text-xs w-12">{t('settings.logWarn')}</Label>
                        <Input
                          id="logLimitWarn"
                          type="number"
                          min={10}
                          max={1000}
                          value={consoleLogLimits.warn}
                          onChange={(e) => setConsoleLogLimits({ warn: parseInt(e.target.value) || 100 })}
                          className="h-7 text-xs"
                        />
                      </div>
                      <div className="flex items-center gap-2">
                        <Label htmlFor="logLimitError" className="text-xs w-12">{t('settings.logError')}</Label>
                        <Input
                          id="logLimitError"
                          type="number"
                          min={10}
                          max={1000}
                          value={consoleLogLimits.error}
                          onChange={(e) => setConsoleLogLimits({ error: parseInt(e.target.value) || 100 })}
                          className="h-7 text-xs"
                        />
                      </div>
                      <div className="flex items-center gap-2">
                        <Label htmlFor="logLimitDebug" className="text-xs w-12">{t('settings.logDebug')}</Label>
                        <Input
                          id="logLimitDebug"
                          type="number"
                          min={10}
                          max={1000}
                          value={consoleLogLimits.debug}
                          onChange={(e) => setConsoleLogLimits({ debug: parseInt(e.target.value) || 100 })}
                          className="h-7 text-xs"
                        />
                      </div>
                    </div>
                    <p className="text-xs text-muted-foreground">
                      {t('settings.consoleLogLimitsHint')}
                    </p>
                  </div>
                )}
              </div>
            </div>
          </div>
        );

      case 'saved-logins':
        return <SavedLogins />;

      case 'site-rules':
        return (
          <SiteRules rules={localSettings.site_rules ?? []} onChange={(rules) => handleChange('site_rules', rules)} />
        );

      default:
        return null;
    }
  };

  const tabLabels: Record<SettingsTab, string> = {
    general: t('settings.tabs.general'),
    downloads: t('settings.tabs.downloads'),
    categories: t('settings.tabs.categories'),
    notifications: t('settings.tabs.notifications'),
    packages: t('packages.title'),
    torrents: t('settings.tabs.torrents'),
    extensions: t('settings.tabs.extensions'),
    dependencies: t('dependencies.title'),
    proxy: t('settings.tabs.proxy'),
    'saved-logins': t('settings.tabs.savedLogins'),
    'site-rules': t('siteRules.title'),
    advanced: t('settings.tabs.advanced'),
  };

  const groups: { title: string; ids: SettingsTab[] }[] = [
    { title: t("settings.preferencesGroup"), ids: ["general", "notifications"] },
    { title: tabLabels.downloads, ids: ["downloads", "categories", "packages", "torrents"] },
    { title: t("settings.connectionsGroup"), ids: ["extensions", "proxy", "saved-logins", "site-rules"] },
    { title: t("settings.systemGroup"), ids: ["dependencies", "advanced"] },
  ];
  const keywords: Record<SettingsTab, string> = {
    general: [t('settings.language'), t('settings.font'), t('settings.theme'), t('settings.listTitle'),
      t('settings.appearanceTitle'), t('settings.view'), 'density sleep startup dark light updates'].join(' '),
    downloads: [t('settings.speedLimitLabel'), t('settings.retrySettings'), t('settings.deletePermanently.label'), 'recycle bin trash folder path concurrent segments data saver metered network'].join(' '),
    notifications: 'sound alerts toasts', packages: 'archive extraction passwords',
    categories: 'extensions folders types', torrents: 'magnet peers seeding upload',
    extensions: 'browser integration port pairing extension', dependencies: 'tools ffmpeg yt-dlp video',
    proxy: `${t('networkAdapter.title')} http socks vpn network adapter interface kill switch`, 'saved-logins': 'credentials passwords',
    'site-rules': `${t('siteRules.headers')} headers user-agent connections proxy domain`, advanced: 'debug developer logs console',
  };
  const term = query.trim().toLocaleLowerCase();
  const results = groups.map(({ title, ids }) => ({
    title,
    items: ids.flatMap((id) => tabs.filter(tab => tab.id === id &&
      [title, tabLabels[id], keywords[id]].join(' ').toLocaleLowerCase().includes(term))),
  })).filter(group => group.items.length);

  return (
    <Dialog open={showSettingsDialog} onOpenChange={handleClose}>
      <DialogContent className="sm:max-w-[940px] w-[96vw] h-[min(780px,94vh)] flex flex-col p-0 gap-0 overflow-hidden bg-ground">
        <DialogHeader className="px-6 py-4 border-b border-border flex-shrink-0 bg-card">
          <DialogTitle className="flex items-center gap-2">
            <Settings2 className="h-5 w-5" />
            {t('settings.title')}
          </DialogTitle>
          <DialogDescription>
            {t('settings.subtitle')}
          </DialogDescription>
        </DialogHeader>

        <div className="flex-1 flex overflow-hidden min-h-0">
          {/* Sidebar */}
          <div className="w-52 min-[940px]:w-60 overflow-y-auto border-e border-border bg-card p-3 shrink-0">
            <div className="relative mb-4">
              <Search className="pointer-events-none absolute start-3 top-2.5 h-4 w-4 text-muted-foreground" />
              <Input type="search" value={query} className="h-9 ps-9" aria-label={t('settings.searchSettings')}
                placeholder={t('settings.searchSettings')} onChange={e => setQuery(e.target.value)}
                onKeyDown={e => {
                  if (e.key === 'Enter' && results.length) {
                    e.preventDefault();
                    setActiveTab(results[0].items[0].id);
                  }
                }} />
            </div>
            <nav className="space-y-4" aria-label={t('settings.title')}>
              {!results.length && <p role="status" className="px-2 text-sm text-muted-foreground">{t('settings.noMatches')}</p>}
              {results.map(({ title, items }) => (
                <section key={title} className="space-y-0.5">
                  <h3 className="px-2 pb-1 text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">{title}</h3>
                  {items.map((tab) => (
                    <button
                      key={tab.id}
                      type="button"
                      aria-current={activeTab === tab.id ? 'page' : undefined}
                      onClick={() => setActiveTab(tab.id)}
                      className={`w-full flex items-center gap-2.5 rounded-lg px-2.5 h-9 text-sm text-start transition-colors ${
                        activeTab === tab.id
                          ? 'bg-selected text-flow-foreground font-semibold'
                          : 'text-foreground/80 hover:bg-accent/50 hover:text-foreground'
                      }`}
                    >
                      {tab.icon}
                      {tabLabels[tab.id]}
                    </button>
                  ))}
                </section>
              ))}
            </nav>
          </div>

          {/* Content */}
          <ScrollArea key={activeTab} className="min-w-0 flex-1">
            <div className="settings-pane px-5 py-4">
              <h2 className="mb-4 text-xl font-semibold">{tabLabels[activeTab]}</h2>
              {renderTabContent()}
            </div>
          </ScrollArea>
        </div>

        <DialogFooter className="px-6 py-3 border-t border-border flex-shrink-0 bg-card">
          <Button variant="outline" onClick={handleClose}>
            {t('common.cancel')}
          </Button>
          <Button onClick={handleSave} disabled={isSaving || !(hasChanges || viewMode !== undefined || density !== undefined || singleDetails !== undefined ||
            groupByPackage !== undefined || createPackageSubfolder !== undefined ||
            saveArchivePasswords !== undefined || askArchivePassword !== undefined || extractionPolicy)}>
            {isSaving ? (
              <>
                <Loader2 className="mr-2 h-4 w-4 animate-spin" />
                {t('settings.saving')}
              </>
            ) : (
              <>
                <Check className="mr-2 h-4 w-4" />
                {t('settings.saveChanges')}
              </>
            )}
          </Button>
        </DialogFooter>
      </DialogContent>
      
      {/* Category Edit/Create Dialog */}
      <CategoryDialog
        open={showCategoryDialog}
        onOpenChange={(open) => {
          setShowCategoryDialog(open);
          if (!open) setEditingCategory(null);
        }}
        editCategory={editingCategory}
      />
    </Dialog>
  );
}
