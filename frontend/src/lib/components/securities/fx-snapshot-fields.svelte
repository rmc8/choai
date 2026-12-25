<script lang="ts">
	import * as Field from '#lib/components/ui/field';
	import * as Select from '#lib/components/ui/select';
	import { Input } from '#lib/components/ui/input';
	import { FX_ROUNDING_OPTIONS, RATE_KIND_OPTIONS, type FxDraft } from '#lib/securities';

	let {
		value = $bindable(),
		idPrefix,
		title = '円換算レート',
	}: { value: FxDraft; idPrefix: string; title?: string } = $props();

	function setKind(next: string): void {
		const match = RATE_KIND_OPTIONS.find((item) => item.value === next);
		if (match !== undefined) value.kind = match.value;
	}

	function setRounding(next: string): void {
		const match = FX_ROUNDING_OPTIONS.find((item) => item.value === next);
		if (match !== undefined) value.rounding = match.value;
	}
</script>

<div class="flex flex-col gap-4 rounded-md border p-4">
	<div class="flex flex-col gap-1">
		<h3 class="text-sm font-medium">{title}</h3>
		<p class="text-muted-foreground text-xs">
			1 USD = 分子 ÷ 分母 円（例: 157.85 円 → 15785 / 100）
		</p>
	</div>
	<Field.FieldGroup>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field.Field>
				<Field.FieldLabel for="{idPrefix}-rate-date">レート日</Field.FieldLabel>
				<Input id="{idPrefix}-rate-date" type="date" bind:value={value.rate_date} />
			</Field.Field>
			<Field.Field>
				<Field.FieldLabel for="{idPrefix}-kind">レート種別</Field.FieldLabel>
				<Select.Root
					type="single"
					value={value.kind}
					items={[...RATE_KIND_OPTIONS]}
					onValueChange={setKind}
				>
					<Select.Trigger id="{idPrefix}-kind" class="w-full">
						<Select.Value placeholder="種別" />
					</Select.Trigger>
					<Select.Content>
						<Select.Group>
							{#each RATE_KIND_OPTIONS as item (item.value)}
								<Select.Item value={item.value} label={item.label}>{item.label}</Select.Item>
							{/each}
						</Select.Group>
					</Select.Content>
				</Select.Root>
			</Field.Field>
			<Field.Field>
				<Field.FieldLabel for="{idPrefix}-source">レート出所</Field.FieldLabel>
				<Input id="{idPrefix}-source" placeholder="mufg-ttm" bind:value={value.source} />
			</Field.Field>
			<Field.Field>
				<Field.FieldLabel for="{idPrefix}-rounding">端数</Field.FieldLabel>
				<Select.Root
					type="single"
					value={value.rounding}
					items={[...FX_ROUNDING_OPTIONS]}
					onValueChange={setRounding}
				>
					<Select.Trigger id="{idPrefix}-rounding" class="w-full">
						<Select.Value placeholder="端数" />
					</Select.Trigger>
					<Select.Content>
						<Select.Group>
							{#each FX_ROUNDING_OPTIONS as item (item.value)}
								<Select.Item value={item.value} label={item.label}>{item.label}</Select.Item>
							{/each}
						</Select.Group>
					</Select.Content>
				</Select.Root>
			</Field.Field>
			<Field.Field>
				<Field.FieldLabel for="{idPrefix}-numerator">分子</Field.FieldLabel>
				<Input
					id="{idPrefix}-numerator"
					inputmode="numeric"
					placeholder="15785"
					bind:value={value.numerator}
				/>
			</Field.Field>
			<Field.Field>
				<Field.FieldLabel for="{idPrefix}-denominator">分母</Field.FieldLabel>
				<Input
					id="{idPrefix}-denominator"
					inputmode="numeric"
					placeholder="100"
					bind:value={value.denominator}
				/>
			</Field.Field>
		</div>
	</Field.FieldGroup>
</div>
