#!/usr/bin/env bash
set -euo pipefail
# Publish logo collection metadata + enable nft feature on store (no chain mint).
cd "/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/app/server"
node --input-type=module <<'JS'
import 'dotenv/config';
import { setRuntimeCluster } from './src/config.js';
import { updateStore, readStore } from './src/services/store.js';
import { publishCollectionMetadata, publishPartnerMintMetadata } from './src/services/nftMetadata.js';

setRuntimeCluster('devnet');
await updateStore((s) => {
  s.settings = { ...s.settings, solanaCluster: 'devnet', nftFeaturesEnabled: true };
});

const uav = {
  id: 'logo-demo',
  name: 'uav.fun Logo NFT',
  mission: 'Official brand partnership certificate (devnet demo metadata).',
  photos: ['https://uavdapp.web.app/uav-fun-logo.png'],
  price: 0.05,
  max: 10,
  flightDate: '2026-08-01',
  flightPeriod: { label: 'Devnet Demo' },
  spec: { Brand: 'uav.fun', Network: 'devnet' },
};

const col = await publishCollectionMetadata(uav);
const mint = await publishPartnerMintMetadata(uav, {
  owner: 'HeKgJZR7eqW3FoX3AWJ15am7D7cMEDzwav19eNFAS7my',
  edition: 1,
  mint: 'PENDING_ONCHAIN_MINT',
});

console.log(JSON.stringify({
  cluster: readStore().settings.solanaCluster,
  nftFeaturesEnabled: readStore().settings.nftFeaturesEnabled,
  collectionUri: col.uri,
  partnerUri: mint.uri,
  image: uav.photos[0],
}, null, 2));
JS
