<script lang="ts">
	import * as Card from '#lib/components/ui/card';
	import * as Field from '#lib/components/ui/field';
	import * as Select from '#lib/components/ui/select';
	import { Alert, AlertDescription } from '#lib/components/ui/alert';
	import { Button } from '#lib/components/ui/button';
	import { Input } from '#lib/components/ui/input';
	import { Spinner } from '#lib/components/ui/spinner';
	import { errorMessage } from '#lib/api/errors';
	import { convertFx, lookupFxRate } from '#lib/api/fx';
	import type { ConvertFxResult, FxRounding, RateKind, RateLookup } from '#lib/api/types';
	import {
		buildConvertFxRequest,
		formatRateFraction,
		formatRateKind,
		FX_ROUNDING_OPTIONS,
		RATE_KIND_OPTIONS
	} from '#lib/fx';
	import { formatYen } from '#lib/format';

	let lookupDate = $state('');
	let lookupKind = $state<RateKind>('ttm');
	let lookupSource = $state('');
	let lookupResult = $state<RateLookup | null>(null);
	let lookupError = $state<string | null>(null);
	let lookupPending = $state(false);

	let convertAmount = $state('');
	let convertDate = $state('');
	let convertKind = $state<RateKind>('ttm');
	let convertSource = $state('');
	let convertRounding = $state<FxRounding>('floor');
	let convertResult = $state<ConvertFxResult | null>(null);
	let convertError = $state<string | null>(null);
	let convertPending = $state(false);

	function setLookupKind(value: string): void {
		const match = RATE_KIND_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) lookupKind = match.value;
	}

	function setConvertKind(value: string): void {
		const match = RATE_KIND_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) convertKind = match.value;
	}

	function setConvertRounding(value: string): void {
		const match = FX_ROUNDING_OPTIONS.find((item) => item.value === value);
		if (match !== undefined) convertRounding = match.value;
	}

	async function submitLookup(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (lookupPending) return;
		lookupPending = true;
		lookupError = null;
		try {
			lookupResult = await lookupFxRate({
				date: lookupDate.trim(),
				kind: lookupKind,
				source: lookupSource.trim()
			});
		} catch (cause) {
			lookupError = errorMessage(cause);
		} finally {
			lookupPending = false;
		}
	}

	async function submitConvert(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (convertPending) return;
		const built = buildConvertFxRequest({
			amount_minor: convertAmount,
			date: convertDate,
			kind: convertKind,
			source: convertSource,
			rounding: convertRounding
		});
		if (!built.ok) {
			convertError = built.message;
			return;
		}
		convertPending = true;
		convertError = null;
		try {
			convertResult = await convertFx(built.input);
		} catch (cause) {
			convertError = errorMessage(cause);
		} finally {
			convertPending = false;
		}
	}
</script>

<div class="flex flex-col gap-6">
	<Card.Root class="min-w-0">
		<Card.Header>
			<Card.Title class="font-serif text-lg font-semibold">レート参照</Card.Title>
			<Card.Description>
				要求日以前で最も近い登録済みレートを参照します
			</Card.Description>
		</Card.Header>
		<Card.Content class="flex flex-col gap-6">
			<form onsubmit={submitLookup} class="flex flex-col gap-4">
				<Field.FieldGroup>
					<div class="grid gap-4 sm:grid-cols-3">
						<Field.Field>
							<Field.FieldLabel for="fx-lookup-date">要求日</Field.FieldLabel>
							<Input id="fx-lookup-date" type="date" bind:value={lookupDate} />
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="fx-lookup-kind">種別</Field.FieldLabel>
							<Select.Root
								type="single"
								value={lookupKind}
								items={[...RATE_KIND_OPTIONS]}
								onValueChange={setLookupKind}
							>
								<Select.Trigger id="fx-lookup-kind" class="w-full">
									<Select.Value placeholder="種別" />
								</Select.Trigger>
								<Select.Content>
									<Select.Group>
										{#each RATE_KIND_OPTIONS as item (item.value)}
											<Select.Item value={item.value} label={item.label} />
										{/each}
									</Select.Group>
								</Select.Content>
							</Select.Root>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="fx-lookup-source">出所</Field.FieldLabel>
							<Input id="fx-lookup-source" placeholder="mufg-ttm" bind:value={lookupSource} />
						</Field.Field>
					</div>
				</Field.FieldGroup>
				{#if lookupError !== null}
					<Alert variant="destructive">
						<AlertDescription>{lookupError}</AlertDescription>
					</Alert>
				{/if}
				<div class="flex justify-end">
					<Button type="submit" disabled={lookupPending}>
						{#if lookupPending}
							<Spinner data-icon="inline-start" />
						{/if}
						参照する
					</Button>
				</div>
			</form>

			{#if lookupResult !== null}
				<dl class="grid grid-cols-2 gap-x-6 gap-y-3 border-t pt-4 sm:grid-cols-3">
					<div class="flex flex-col gap-1">
						<dt class="text-muted-foreground text-xs">要求日</dt>
						<dd class="font-mono text-sm">{lookupResult.requested_date}</dd>
					</div>
					<div class="flex flex-col gap-1">
						<dt class="text-muted-foreground text-xs">適用日</dt>
						<dd class="font-mono text-sm">{lookupResult.used_date}</dd>
					</div>
					<div class="flex flex-col gap-1">
						<dt class="text-muted-foreground text-xs">日付の一致</dt>
						<dd class="text-sm">{lookupResult.shifted ? 'ずれあり' : '一致'}</dd>
					</div>
					<div class="flex flex-col gap-1">
						<dt class="text-muted-foreground text-xs">種別</dt>
						<dd class="text-sm">{formatRateKind(lookupResult.rate.kind)}</dd>
					</div>
					<div class="flex flex-col gap-1">
						<dt class="text-muted-foreground text-xs">出所</dt>
						<dd class="font-mono text-sm">{lookupResult.rate.source}</dd>
					</div>
					<div class="flex flex-col gap-1">
						<dt class="text-muted-foreground text-xs">採用レート（分子 / 分母）</dt>
						<dd class="font-mono text-sm tabular-nums">
							{formatRateFraction(lookupResult.rate.numerator, lookupResult.rate.denominator)}
						</dd>
					</div>
				</dl>
			{/if}
		</Card.Content>
	</Card.Root>

	<Card.Root class="min-w-0">
		<Card.Header>
			<Card.Title class="font-serif text-lg font-semibold">円換算</Card.Title>
			<Card.Description>
				登録済みレートを参照して USD を円へ換算します（USD のみ対応）
			</Card.Description>
		</Card.Header>
		<Card.Content class="flex flex-col gap-6">
			<form onsubmit={submitConvert} class="flex flex-col gap-4">
				<Field.FieldGroup>
					<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
						<Field.Field>
							<Field.FieldLabel for="fx-convert-amount">金額（USD セント）</Field.FieldLabel>
							<Input
								id="fx-convert-amount"
								type="number"
								inputmode="numeric"
								step="1"
								class="text-right tabular-nums"
								placeholder="1234"
								value={convertAmount}
								oninput={(event) => (convertAmount = event.currentTarget.value)}
							/>
							<Field.FieldDescription>
								USD の最小単位（セント）。例: 12.34 USD → 1234
							</Field.FieldDescription>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="fx-convert-date">要求日</Field.FieldLabel>
							<Input id="fx-convert-date" type="date" bind:value={convertDate} />
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="fx-convert-kind">種別</Field.FieldLabel>
							<Select.Root
								type="single"
								value={convertKind}
								items={[...RATE_KIND_OPTIONS]}
								onValueChange={setConvertKind}
							>
								<Select.Trigger id="fx-convert-kind" class="w-full">
									<Select.Value placeholder="種別" />
								</Select.Trigger>
								<Select.Content>
									<Select.Group>
										{#each RATE_KIND_OPTIONS as item (item.value)}
											<Select.Item value={item.value} label={item.label} />
										{/each}
									</Select.Group>
								</Select.Content>
							</Select.Root>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="fx-convert-source">出所</Field.FieldLabel>
							<Input id="fx-convert-source" placeholder="mufg-ttm" bind:value={convertSource} />
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="fx-convert-rounding">端数処理</Field.FieldLabel>
							<Select.Root
								type="single"
								value={convertRounding}
								items={[...FX_ROUNDING_OPTIONS]}
								onValueChange={setConvertRounding}
							>
								<Select.Trigger id="fx-convert-rounding" class="w-full">
									<Select.Value placeholder="端数処理" />
								</Select.Trigger>
								<Select.Content>
									<Select.Group>
										{#each FX_ROUNDING_OPTIONS as item (item.value)}
											<Select.Item value={item.value} label={item.label} />
										{/each}
									</Select.Group>
								</Select.Content>
							</Select.Root>
						</Field.Field>
					</div>
				</Field.FieldGroup>
				{#if convertError !== null}
					<Alert variant="destructive">
						<AlertDescription>{convertError}</AlertDescription>
					</Alert>
				{/if}
				<div class="flex justify-end">
					<Button type="submit" disabled={convertPending}>
						{#if convertPending}
							<Spinner data-icon="inline-start" />
						{/if}
						換算する
					</Button>
				</div>
			</form>

			{#if convertResult !== null}
				<div class="flex flex-col gap-4 border-t pt-4">
					<div class="flex flex-col gap-1">
						<span class="text-muted-foreground text-xs">円換算額</span>
						<span class="font-serif text-4xl font-semibold tabular-nums">
							{formatYen(convertResult.yen)}
							<span class="text-muted-foreground ml-1 font-sans text-base font-normal">円</span>
						</span>
					</div>
					<dl class="grid grid-cols-2 gap-x-6 gap-y-3 sm:grid-cols-3">
						<div class="flex flex-col gap-1">
							<dt class="text-muted-foreground text-xs">要求日</dt>
							<dd class="font-mono text-sm">{convertResult.lookup.requested_date}</dd>
						</div>
						<div class="flex flex-col gap-1">
							<dt class="text-muted-foreground text-xs">適用日</dt>
							<dd class="font-mono text-sm">{convertResult.lookup.used_date}</dd>
						</div>
						<div class="flex flex-col gap-1">
							<dt class="text-muted-foreground text-xs">日付の一致</dt>
							<dd class="text-sm">{convertResult.lookup.shifted ? 'ずれあり' : '一致'}</dd>
						</div>
						<div class="flex flex-col gap-1">
							<dt class="text-muted-foreground text-xs">種別</dt>
							<dd class="text-sm">{formatRateKind(convertResult.lookup.rate.kind)}</dd>
						</div>
						<div class="flex flex-col gap-1">
							<dt class="text-muted-foreground text-xs">出所</dt>
							<dd class="font-mono text-sm">{convertResult.lookup.rate.source}</dd>
						</div>
						<div class="flex flex-col gap-1">
							<dt class="text-muted-foreground text-xs">採用レート（分子 / 分母）</dt>
							<dd class="font-mono text-sm tabular-nums">
								{formatRateFraction(
									convertResult.lookup.rate.numerator,
									convertResult.lookup.rate.denominator
								)}
							</dd>
						</div>
					</dl>
				</div>
			{/if}
		</Card.Content>
	</Card.Root>
</div>
