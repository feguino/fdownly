import { expect, test } from 'vitest';
import { currentPlaylistLink, currentVideoLink, isSocialPage } from './social-links';

test('video pages give their link without tracking parts', () => {
  const pages: Array<[string, string]> = [
    ['https://www.youtube.com/watch?v=abc&list=PL1&t=9', 'https://www.youtube.com/watch?v=abc'],
    ['https://www.facebook.com/reel/123?x=1', 'https://www.facebook.com/reel/123'],
    ['https://vimeo.com/76979871/abcdef0123?share=copy', 'https://vimeo.com/76979871/abcdef0123'],
    ['https://vimeo.com/channels/staffpicks/76979871', 'https://vimeo.com/channels/staffpicks/76979871'],
    ['https://x.com/nasa/status/1234567890?s=20', 'https://x.com/nasa/status/1234567890'],
    ['https://x.com/nasa/status/1234567890/video/1', 'https://x.com/nasa/status/1234567890'],
    ['https://www.instagram.com/reel/Cabc_-1/?igsh=1', 'https://www.instagram.com/reel/Cabc_-1'],
    ['https://www.twitch.tv/videos/99?t=1s', 'https://www.twitch.tv/videos/99'],
    ['https://www.twitch.tv/someone/clip/Funny-One_1', 'https://www.twitch.tv/someone/clip/Funny-One_1'],
    ['https://www.twitch.tv/someone', 'https://www.twitch.tv/someone'],
    ['https://clips.twitch.tv/Funny-One_1', 'https://clips.twitch.tv/Funny-One_1'],
    ['https://streamable.com/moo12', 'https://streamable.com/moo12'],
    ['https://rumble.com/v1abc-some-title.html?e9s=1', 'https://rumble.com/v1abc-some-title.html'],
    ['https://www.bilibili.com/video/BV1xx411c7mD/?spm=1&p=2', 'https://www.bilibili.com/video/BV1xx411c7mD?p=2'],
    ['https://www.ted.com/talks/some_talk?language=en', 'https://www.ted.com/talks/some_talk'],
  ];
  for (const [href, link] of pages) {
    expect(isSocialPage(href), href).toBe(true);
    expect(currentVideoLink(null, href), href).toBe(link);
  }
});

test('other pages of these sites keep the generic detector', () => {
  for (const href of [
    'https://vimeo.com/features', 'https://x.com/home', 'https://www.instagram.com/nasa/', 'https://www.twitch.tv/directory',
    'https://streamable.com/', 'https://rumble.com/c/someone', 'https://www.ted.com/talks', 'https://example.com/status/1',
    'https://notx.com/a/status/12', 'https://x.com.evil.test/a/status/12',
  ]) {
    expect(isSocialPage(href), href).toBe(false);
    expect(currentVideoLink(null, href), href).toBeNull();
  }
  // Their players show nothing the detector could use, on any page.
  expect(isSocialPage('https://www.youtube.com/')).toBe(true);
  expect(currentVideoLink(null, 'https://www.youtube.com/')).toBeNull();
});

test('a video among the replies of a post on X is the reply’s', () => {
  const link = { getAttribute: () => '/other/status/222' };
  const article = { querySelector: () => ({ closest: () => link }) };
  const video = { closest: () => article } as unknown as HTMLVideoElement;
  expect(currentVideoLink(video, 'https://x.com/nasa/status/111')).toBe('https://x.com/other/status/222');
});

test('a video opened from a playlist names that playlist', () => {
  expect(currentPlaylistLink('https://www.youtube.com/watch?v=abc&list=PL1&index=4')).toBe('https://www.youtube.com/watch?v=abc&list=PL1');
  expect(currentPlaylistLink('https://www.youtube.com/watch?v=abc')).toBeNull();
  expect(currentPlaylistLink('https://vimeo.com/1?v=1&list=2')).toBeNull();
});
