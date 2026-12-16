import { useFrontmatter, useLocaleSiteData, useNav, usePage, useSite } from '@rspress/core/runtime';

export interface NavLink {
  text: string;
  link: string;
  activeMatch?: string;
}

export interface NavSection {
  title: string;
  links: { text: string; link: string }[];
}

// Sidebar entries as Rspress hands them to the theme: a section header, a divider, a page, or a directory
// that holds more entries and may have no page of its own.
interface SidebarEntry {
  sectionHeaderText?: string;
  dividerType?: string;
  text?: string;
  link?: string;
  items?: SidebarEntry[];
}

// A directory without an index page links to its first page.
function firstLink(entry: SidebarEntry): string | undefined {
  return entry.link ?? entry.items?.map(firstLink).find(Boolean);
}

// The links the header and the footer draw, read from the two files that define them: `_nav.json` (the primary
// links) and the guide's `_meta.json` (the sections), already in the language of the page. Renaming or removing
// a page there changes every place that links to it, so no list of links lives in a component.
export function useSiteNav() {
  const nav = useNav() as NavLink[];
  const { sidebar } = useLocaleSiteData();
  const { site } = useSite();

  const sections: NavSection[] = [];
  for (const entry of Object.values(sidebar).flat() as SidebarEntry[]) {
    if (entry.sectionHeaderText) {
      sections.push({ title: entry.sectionHeaderText, links: [] });
    } else if (entry.text && sections.length > 0) {
      const link = firstLink(entry);
      if (link) sections[sections.length - 1].links.push({ text: entry.text, link });
    }
  }

  const linked = new Set(sections.flatMap((s) => s.links.map((l) => l.link)));
  const github = site.themeConfig.socialLinks?.find((s) => s.icon === 'github')?.content;

  return {
    primary: nav,
    // Sections that would render empty are left out.
    sections: sections.filter((s) => s.links.length > 0),
    // Primary links the sections do not already list (the release notes).
    extra: nav.filter((item) => !linked.has(item.link)),
    github: typeof github === 'string' ? github : undefined,
  };
}

// A page with the docs sidebar: the guide pages. The release notes (`sidebar: false`), the home page, and the
// 404 page are not. The wide layout and the slim footer apply to these pages only.
export function useHasSidebar() {
  const { page } = usePage();
  const { frontmatter } = useFrontmatter();
  return page.pageType === 'doc' && frontmatter?.sidebar !== false;
}
