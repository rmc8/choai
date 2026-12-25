<script lang="ts">
	import { toast } from 'svelte-sonner';
	import * as Card from '#lib/components/ui/card';
	import * as Field from '#lib/components/ui/field';
	import * as Select from '#lib/components/ui/select';
	import { Alert, AlertDescription } from '#lib/components/ui/alert';
	import { Button } from '#lib/components/ui/button';
	import { Input } from '#lib/components/ui/input';
	import { Spinner } from '#lib/components/ui/spinner';
	import { createBackup, exportCsvText, exportJsonText } from '#lib/api/backup';
	import { errorMessage } from '#lib/api/errors';
	import {
		downloadText,
		EXPORT_JSON_FILENAME,
		EXPORT_TABLES,
		exportCsvFilename,
		type ExportTable
	} from '#lib/data';

	let dest = $state('');
	let backupPath = $state<string | null>(null);
	let backupError = $state<string | null>(null);
	let backupPending = $state(false);

	let selectedTable = $state<ExportTable>('accounts');
	let exportError = $state<string | null>(null);
	let exportPending = $state<'json' | 'csv' | null>(null);

	const tableItems = EXPORT_TABLES.map((table) => ({ value: table, label: table }));

	function setTable(value: string): void {
		const match = EXPORT_TABLES.find((item) => item === value);
		if (match !== undefined) selectedTable = match;
	}

	async function submitBackup(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (backupPending) return;
		backupPending = true;
		backupError = null;
		backupPath = null;
		try {
			const created = await createBackup(dest.trim());
			backupPath = created.path;
			toast.success('バックアップを作成しました');
		} catch (cause) {
			backupError = errorMessage(cause);
		} finally {
			backupPending = false;
		}
	}

	async function downloadJson(): Promise<void> {
		if (exportPending !== null) return;
		exportPending = 'json';
		exportError = null;
		try {
			const text = await exportJsonText();
			downloadText(EXPORT_JSON_FILENAME, text, 'application/json;charset=utf-8');
		} catch (cause) {
			exportError = errorMessage(cause);
		} finally {
			exportPending = null;
		}
	}

	async function downloadCsv(): Promise<void> {
		if (exportPending !== null) return;
		exportPending = 'csv';
		exportError = null;
		try {
			const text = await exportCsvText(selectedTable);
			downloadText(exportCsvFilename(selectedTable), text, 'text/csv;charset=utf-8');
		} catch (cause) {
			exportError = errorMessage(cause);
		} finally {
			exportPending = null;
		}
	}
</script>

<div class="flex flex-col gap-6">
	<Card.Root class="min-w-0">
		<Card.Header>
			<Card.Title class="font-serif text-lg font-semibold">バックアップ作成</Card.Title>
			<Card.Description>
				データベースの整合的なスナップショット（SQLite）を指定パスへ作成します
			</Card.Description>
		</Card.Header>
		<Card.Content class="flex flex-col gap-4">
			<form onsubmit={submitBackup} class="flex flex-col gap-4">
				<Field.FieldGroup>
					<Field.Field>
						<Field.FieldLabel for="backup-dest">保存先の絶対パス</Field.FieldLabel>
						<Input
							id="backup-dest"
							class="font-mono"
							placeholder="/Users/you/choai-backup.sqlite"
							bind:value={dest}
						/>
						<Field.FieldDescription>
							作成先はサーバー側の絶対パス。既存ファイルは上書きできません（409）。復元は CLI / オフライン手順で行います。
						</Field.FieldDescription>
					</Field.Field>
				</Field.FieldGroup>
				{#if backupError !== null}
					<Alert variant="destructive">
						<AlertDescription>{backupError}</AlertDescription>
					</Alert>
				{/if}
				{#if backupPath !== null}
					<Alert>
						<AlertDescription class="font-mono text-xs break-all">
							作成済み: {backupPath}
						</AlertDescription>
					</Alert>
				{/if}
				<div class="flex justify-end">
					<Button type="submit" disabled={backupPending}>
						{#if backupPending}
							<Spinner data-icon="inline-start" />
						{/if}
						バックアップを作成
					</Button>
				</div>
			</form>
		</Card.Content>
	</Card.Root>

	<Card.Root class="min-w-0">
		<Card.Header>
			<Card.Title class="font-serif text-lg font-semibold">エクスポート</Card.Title>
			<Card.Description>
				サーバーから取得した JSON・CSV をそのまま保存します
			</Card.Description>
		</Card.Header>
		<Card.Content class="flex flex-col gap-6">
			<div class="flex flex-wrap items-center justify-between gap-4 border-b pb-4">
				<div class="flex flex-col gap-1">
					<span class="text-sm font-medium">全テーブル JSON</span>
					<span class="text-muted-foreground font-mono text-xs">{EXPORT_JSON_FILENAME}</span>
				</div>
				<Button
					type="button"
					variant="outline"
					disabled={exportPending !== null}
					onclick={() => void downloadJson()}
				>
					{#if exportPending === 'json'}
						<Spinner data-icon="inline-start" />
					{/if}
					JSON をダウンロード
				</Button>
			</div>

			<div class="flex flex-col gap-4 sm:flex-row sm:items-end">
				<Field.Field class="flex-1 sm:max-w-xs">
					<Field.FieldLabel for="export-table">対象テーブル（CSV）</Field.FieldLabel>
					<Select.Root
						type="single"
						value={selectedTable}
						items={tableItems}
						onValueChange={setTable}
					>
						<Select.Trigger id="export-table" class="w-full font-mono text-xs">
							<Select.Value placeholder="テーブルを選択" />
						</Select.Trigger>
						<Select.Content>
							<Select.Group>
								{#each tableItems as item (item.value)}
									<Select.Item value={item.value} label={item.label} class="font-mono text-xs" />
								{/each}
							</Select.Group>
						</Select.Content>
					</Select.Root>
				</Field.Field>
				<Button
					type="button"
					variant="outline"
					disabled={exportPending !== null}
					onclick={() => void downloadCsv()}
				>
					{#if exportPending === 'csv'}
						<Spinner data-icon="inline-start" />
					{/if}
					CSV をダウンロード
				</Button>
			</div>

			{#if exportError !== null}
				<Alert variant="destructive">
					<AlertDescription>{exportError}</AlertDescription>
				</Alert>
			{/if}
		</Card.Content>
	</Card.Root>
</div>
