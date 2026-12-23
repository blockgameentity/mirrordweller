import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

type JsonRecord = Record<string, unknown>;

type ThirdPartyLicenseEntry = {
    id: string;
    name: string;
    version: string;
    license: string;
    sourceType: string;
    sourceLabel: string;
    projectUrl?: string;
    noticeTexts: string[];
    needsReview: boolean;
};

type CargoMetadataPackage = {
    id: string;
    name: string;
    version: string;
    license: string;
    licenseFile: string;
    repository: string;
    homepage: string;
    manifestPath: string;
};

type CargoMetadata = {
    workspaceMembers: string[];
    packages: CargoMetadataPackage[];
};

const rootDir = path.join(import.meta.dirname, '..');
const crateLicenseFilePattern = /^(licen[cs]e|copying|notice|unlicense)/i;
const defaultLoggerTarget = 'x86_64-unknown-linux-musl';
const vendoredLicenseDir = path.join(
    rootDir,
    'scripts',
    'third-party-license-texts'
);
const missingLicenseText =
    'No local license text was generated for this entry.';

function isRecord(value: unknown): value is JsonRecord {
    return Boolean(value && typeof value === 'object' && !Array.isArray(value));
}

function normalizeWhitespace(value: unknown): string {
    return String(value ?? '')
        .replace(/\r\n/g, '\n')
        .trim();
}

function sanitizeId(value: unknown): string {
    return String(value)
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-|-$/g, '');
}

function entryLabel(entry: ThirdPartyLicenseEntry): string {
    return `${entry.name}${entry.version ? ` ${entry.version}` : ''}${entry.license ? ` (${entry.license})` : ''}`;
}

function createThirdPartyNoticeText(
    entries: readonly ThirdPartyLicenseEntry[],
    title = 'VRCX-0 Third-Party Notices'
): string {
    const lines = [title, '', `Generated: ${new Date().toISOString()}`, ''];

    if (entries.some((entry) => /\bIJG\b/.test(entry.license))) {
        lines.push(
            'This software is based in part on the work of the Independent JPEG Group.',
            ''
        );
    }

    if (!entries.length) {
        lines.push('No license manifest was available.', '');
        return `${lines.join('\n').trimEnd()}\n`;
    }

    const groups = new Map<string, ThirdPartyLicenseEntry[]>();
    for (const entry of entries) {
        const label = entry.sourceLabel || 'Third-party dependency';
        const entriesForLabel = groups.get(label) || [];
        entriesForLabel.push(entry);
        groups.set(label, entriesForLabel);
    }

    const sortedLabels = [...groups.keys()].sort((left, right) =>
        left.localeCompare(right)
    );
    for (const label of sortedLabels) {
        lines.push(
            '========================================',
            label,
            '========================================',
            ''
        );
        const usersByText = new Map<string, string[]>();
        const entriesWithoutText: string[] = [];
        for (const entry of groups.get(label) || []) {
            if (!entry.noticeTexts.length) {
                entriesWithoutText.push(entryLabel(entry));
            }
            for (const text of entry.noticeTexts) {
                const users = usersByText.get(text) || [];
                users.push(entryLabel(entry));
                usersByText.set(text, users);
            }
        }
        for (const [text, users] of usersByText) {
            lines.push(
                '## Used by',
                ...users.map((user) => `- ${user}`),
                '',
                text,
                ''
            );
        }
        for (const user of entriesWithoutText) {
            lines.push(`## ${user}`, '', missingLicenseText, '');
        }
    }

    return `${lines.join('\n').trimEnd()}\n`;
}

function createLicenseManifest(entries: readonly ThirdPartyLicenseEntry[]) {
    const noticeTexts: string[] = [];
    const textIndexes = new Map<string, number>();
    const textIndex = (text: string) => {
        let index = textIndexes.get(text);
        if (index === undefined) {
            index = noticeTexts.length;
            noticeTexts.push(text);
            textIndexes.set(text, index);
        }
        return index;
    };
    return {
        generatedAt: new Date().toISOString(),
        noticePath: 'licenses/THIRD_PARTY_NOTICES.txt',
        noticeTexts,
        entries: entries.map(({ noticeTexts: texts, ...entry }) => ({
            ...entry,
            noticeTextIndexes: texts.map(textIndex)
        }))
    };
}

function parseCargoMetadata(value: unknown): CargoMetadata {
    if (!isRecord(value)) {
        throw new Error('Cargo metadata must be an object');
    }
    const workspaceMembers = Array.isArray(value.workspace_members)
        ? value.workspace_members.map(String)
        : [];
    const packages = Array.isArray(value.packages)
        ? value.packages.filter(isRecord).map((pkg): CargoMetadataPackage => ({
              id: normalizeWhitespace(pkg.id),
              name: normalizeWhitespace(pkg.name),
              version: normalizeWhitespace(pkg.version),
              license: normalizeWhitespace(pkg.license),
              licenseFile: normalizeWhitespace(pkg.license_file),
              repository: normalizeWhitespace(pkg.repository),
              homepage: normalizeWhitespace(pkg.homepage),
              manifestPath: normalizeWhitespace(pkg.manifest_path)
          }))
        : [];
    return { workspaceMembers, packages };
}

function parseCargoTreePackages(output: string): Set<string> {
    const packages = new Set<string>();
    for (const line of output.split('\n')) {
        const match = /^(\S+) v(\S+)/.exec(line.trim());
        if (match) {
            packages.add(`${match[1]} ${match[2]}`);
        }
    }
    return packages;
}

function readCrateLicenseTexts(manifestPath: string): string[] {
    if (!manifestPath || !fs.existsSync(manifestPath)) {
        return [];
    }
    // Vendored crates can be links into their repository.
    const crateDir = fs.realpathSync(path.dirname(manifestPath));
    const own = readLicenseTexts(crateDir);
    if (own.length) {
        return own;
    }
    // A crate from a git repository: its license is kept at the top.
    const repository = path.join(crateDir, '..', '..');
    return path.basename(path.dirname(crateDir)) === 'crates' &&
        fs.existsSync(path.join(repository, 'Cargo.toml'))
        ? readLicenseTexts(repository)
        : [];
}

function readLicenseTexts(directory: string): string[] {
    return fs
        .readdirSync(directory, { withFileTypes: true })
        .filter(
            (file) => file.isFile() && crateLicenseFilePattern.test(file.name)
        )
        .map((file) => file.name)
        .sort((left, right) => left.localeCompare(right))
        .map((name) =>
            normalizeWhitespace(
                fs.readFileSync(path.join(directory, name), 'utf8')
            )
        )
        .filter(Boolean);
}

function readVendoredLicenseTexts(crateName: string): string[] {
    const licensePath = path.join(vendoredLicenseDir, `${crateName}.txt`);
    if (!fs.existsSync(licensePath)) {
        return [];
    }
    return [normalizeWhitespace(fs.readFileSync(licensePath, 'utf8'))];
}

function readCargoMetadata(filterPlatform?: string): CargoMetadata {
    const args = [
        'metadata',
        '--format-version',
        '1',
        '--manifest-path',
        path.join(rootDir, 'Cargo.toml')
    ];
    if (filterPlatform) {
        args.push('--filter-platform', filterPlatform);
    }
    const output = execFileSync('cargo', args, {
        encoding: 'utf8',
        maxBuffer: 1024 * 1024 * 64
    });
    return parseCargoMetadata(JSON.parse(output));
}

function rustEntries(
    metadata: CargoMetadata,
    includedPackages?: ReadonlySet<string>
): ThirdPartyLicenseEntry[] {
    const workspaceMemberIds = new Set(metadata.workspaceMembers);
    return metadata.packages
        .filter((pkg) => !workspaceMemberIds.has(pkg.id))
        .filter(
            (pkg) =>
                !includedPackages ||
                includedPackages.has(`${pkg.name} ${pkg.version}`)
        )
        .map((pkg): ThirdPartyLicenseEntry => {
            const license = normalizeWhitespace(
                pkg.license || (pkg.licenseFile ? `See ${pkg.licenseFile}` : '')
            );
            const crateTexts = readCrateLicenseTexts(pkg.manifestPath);
            const noticeTexts = crateTexts.length
                ? crateTexts
                : readVendoredLicenseTexts(pkg.name);

            return {
                id: `rust-${sanitizeId(`${pkg.name}-${pkg.version}`)}`,
                name: pkg.name,
                version: pkg.version,
                license,
                sourceType: 'rust',
                sourceLabel: 'Rust dependency',
                projectUrl: normalizeWhitespace(pkg.repository || pkg.homepage),
                noticeTexts,
                needsReview: !license && !noticeTexts.length
            };
        });
}

function readShippedPackages(
    packageName: string,
    target?: string
): Set<string> {
    const output = execFileSync(
        'cargo',
        [
            'tree',
            '--manifest-path',
            path.join(rootDir, 'Cargo.toml'),
            '-p',
            packageName,
            '-e',
            'normal',
            ...(target ? ['--target', target] : []),
            '--prefix',
            'none',
            '--format',
            '{p}'
        ],
        { encoding: 'utf8', maxBuffer: 1024 * 1024 * 64 }
    );
    return parseCargoTreePackages(output);
}

function writeLoggerNotices(outputPath: string, target: string): void {
    const entries = rustEntries(
        readCargoMetadata(target),
        readShippedPackages('vrcx-0-logger', target)
    ).sort((left, right) => left.name.localeCompare(right.name));
    fs.mkdirSync(path.dirname(outputPath), { recursive: true });
    fs.writeFileSync(
        outputPath,
        createThirdPartyNoticeText(
            entries,
            'VRCX-0 Self-hosted Recorder Third-Party Notices'
        )
    );
    console.log(
        `Generated recorder third-party notices with ${entries.length} entries.`
    );
}

// The fonts and icons the Rune app carries inside the program.
function bundledAssetEntries(): ThirdPartyLicenseEntry[] {
    return [
        [
            'Geist',
            'geist-OFL.txt',
            'OFL-1.1',
            'https://github.com/vercel/geist-font'
        ],
        ['Inter', 'inter-OFL.txt', 'OFL-1.1', 'https://github.com/rsms/inter'],
        [
            'Lucide',
            'lucide-ISC.txt',
            'ISC',
            'https://github.com/lucide-icons/lucide'
        ]
    ].map(([name, file, license, projectUrl]) => ({
        id: `asset-${sanitizeId(name)}`,
        name,
        version: '',
        license,
        sourceType: 'asset',
        sourceLabel: 'Bundled font or icons',
        projectUrl,
        noticeTexts: [
            normalizeWhitespace(
                fs.readFileSync(path.join(rootDir, 'LICENSES', file), 'utf8')
            )
        ],
        needsReview: false
    }));
}

// Everything linked into the Rune app: the list its About page shows, and the
// same as plain text.
function writeAppLicenses(directory: string, target?: string): void {
    const entries = [
        ...bundledAssetEntries(),
        ...rustEntries(
            readCargoMetadata(target),
            readShippedPackages('vrcx-0-gui-rune', target)
        )
    ].sort((left, right) => left.name.localeCompare(right.name));
    const manifest = createLicenseManifest(entries);
    fs.mkdirSync(directory, { recursive: true });
    fs.writeFileSync(
        path.join(directory, 'third-party-licenses.json'),
        JSON.stringify(manifest)
    );
    fs.writeFileSync(
        path.join(directory, 'THIRD_PARTY_NOTICES.txt'),
        createThirdPartyNoticeText(entries)
    );
    const review = entries.filter((entry) => entry.needsReview);
    const textless = entries.filter((entry) => !entry.noticeTexts.length);
    console.log(
        `Generated app third-party licenses with ${entries.length} entries (${review.length} requiring review, ${textless.length} without a text).`
    );
}

function main(): void {
    const appFlag = process.argv.indexOf('--app');
    if (appFlag >= 0) {
        const directory = process.argv[appFlag + 1];
        if (!directory) {
            throw new Error('--app requires an output directory');
        }
        const targetFlag = process.argv.indexOf('--target');
        writeAppLicenses(
            path.resolve(directory),
            targetFlag >= 0 ? process.argv[targetFlag + 1] : undefined
        );
        return;
    }

    const loggerFlag = process.argv.indexOf('--logger');
    if (loggerFlag >= 0) {
        const outputPath = process.argv[loggerFlag + 1];
        if (!outputPath) {
            throw new Error('--logger requires an output path');
        }
        const targetFlag = process.argv.indexOf('--target');
        const target =
            targetFlag >= 0
                ? process.argv[targetFlag + 1]
                : defaultLoggerTarget;
        if (!target) {
            throw new Error('--target requires a Rust target triple');
        }
        writeLoggerNotices(path.resolve(outputPath), target);
        return;
    }

    throw new Error('Pass --app <directory> or --logger <file>');
}

if (
    process.argv[1] &&
    import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href
) {
    main();
}

export {
    createLicenseManifest,
    createThirdPartyNoticeText,
    parseCargoMetadata,
    parseCargoTreePackages,
    readCrateLicenseTexts,
    sanitizeId
};
