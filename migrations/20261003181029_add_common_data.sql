CREATE TABLE games (
    id UUID PRIMARY KEY,
    name TEXT UNIQUE NOT NULL,
    abbreviation TEXT UNIQUE NOT NULL
);

CREATE TABLE tracks (
    id UUID PRIMARY KEY,
    name TEXT UNIQUE NOT NULL,
    abbreviation TEXT UNIQUE NOT NULL,
    country TEXT NOT NULL,
    is_clockwise BOOLEAN NOT NULL DEFAULT TRUE
);

CREATE TABLE track_layouts (
    id UUID PRIMARY KEY,
    track_id UUID NOT NULL,
    name TEXT NOT NULL,
    length INTEGER NOT NULL,
    turns INTEGER NOT NULL,
    FOREIGN KEY (track_id) REFERENCES tracks(id) ON DELETE CASCADE
);

CREATE TABLE cars (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    class TEXT NOT NULL
);

-- Add seed data
INSERT INTO games (id, name, abbreviation)
VALUES
    ('333a5bc5-6cd8-409d-bff3-2e6dc696bddf', 'Assetto Corsa Competizione', 'ACC'),
    ('265127dd-2753-4437-b175-bffd6e18f132', 'Le Mans Ultimate', 'LMU'),
    ('4df3031e-681c-48f3-bd50-6d8c3cffae1b', 'F1 2020', 'F1 20');

INSERT INTO tracks (id, name, abbreviation, country, is_clockwise)
VALUES
    ('ae1a0c44-2df2-4335-8cba-541fa1873ddc', 'Circuit de Barcelona-Catalunya', 'Barcelona', 'Spain', TRUE),
    ('39c0432c-7d06-489a-9ada-4da651c9634f', 'Brands Hatch Circuit', 'Brands Hatch', 'United Kingdom', TRUE),
    ('213bda33-fe68-44c2-9790-a906854afdcd', 'Circuit of the Americas', 'COTA', 'United States', FALSE),
    ('abd21f9e-a58f-4609-accc-5d2e48977603', 'Donington Park', 'Donington', 'United Kingdom', TRUE),
    ('4bc3e972-abad-4999-a4d3-db33fa1a8171', 'Hungaroring', 'Hungaroring', 'Hungary', TRUE),
    ('2b34b5e8-e286-40e1-9abb-369345ed84a4', 'Autodromo Internazionale Enzo e Dino Ferrari', 'Imola', 'Italy', FALSE),
    ('e7ac94f0-35d3-4b4c-bb0b-a775c14dacdf', 'Indianapolis Motor Speedway', 'Indianapolis', 'United States', TRUE),
    ('827da87b-562f-4614-8fb7-604d02e7af48', 'Kyalami Grand Prix Circuit', 'Kyalami', 'South Africa', FALSE),
    ('52936a02-f343-4a58-a6a0-1731274fa0a5', 'WeatherTech Raceway Laguna Seca', 'Laguna Seca', 'United States', FALSE),
    ('f46ab825-7d39-40db-9d51-590073ce8a17', 'Misano World Circuit', 'Misano', 'Italy', TRUE),
    ('2cfa64f0-153a-49e9-a1fb-7889f2127abf', 'Monza Circuit', 'Monza', 'Italy', TRUE),
    ('28b0bc43-a811-44e5-8071-0987632bec78', 'Mount Panorama Circuit', 'Mount Panorama', 'Australia', FALSE),
    ('93fe64d3-4dc7-40c7-b4eb-3bd75e018f28', 'Nürburgring', 'Nürburgring', 'Germany', TRUE),
    ('cd378207-864e-49dd-bb96-9b461679faef', 'Oulton Park', 'Oulton Park', 'United Kingdom', TRUE),
    ('05d645d0-53e6-462d-ab26-aee0eb28a81b', 'Circuit Paul Ricard', 'Paul Ricard', 'France', TRUE),
    ('4b36c99b-cd92-46aa-b01f-19bfcd5df0cf', 'Red Bull Ring', 'Red Bull Ring', 'Austria', TRUE),
    ('5dce909e-99bf-405a-b94e-3c4586be5842', 'Silverstone Circuit', 'Silverstone', 'United Kingdom', TRUE),
    ('8136cf89-f0e9-496b-b605-f71d7a849027', 'Snetterton Circuit', 'Snetterton', 'United Kingdom', TRUE),
    ('24d0ad84-c1b5-4bc9-915c-356e5be1b257', 'Circuit de Spa-Francorchamps', 'Spa', 'Belgium', TRUE),
    ('79949ba8-bc44-4cb4-9036-dd85435e438a', 'Suzuka Circuit', 'Suzuka', 'Japan', TRUE),
    ('24b64cd4-88cc-46f7-906e-de80456b32b6', 'Circuit Ricardo Tormo', 'Valencia', 'Spain', FALSE),
    ('5ba94cde-1373-409d-b8b1-2ba6ebb7377a', 'Watkins Glen International', 'Watkins Glen', 'United States', TRUE),
    ('56d08b7a-566c-4b36-9ac0-e3e03259d361', 'Circuit Zandvoort', 'Zandvoort', 'Netherlands', TRUE),
    ('adb56fe2-1d31-4b8d-8641-2d58bd3cb994', 'Circuit Zolder', 'Zolder', 'Belgium', TRUE);

INSERT INTO track_layouts (id, track_id, name, length, turns)
VALUES
    ('6dc49cc9-df54-4c36-a524-9bbd028fb821', 'ae1a0c44-2df2-4335-8cba-541fa1873ddc', 'GP', 4655, 16),
    ('3709dbbb-b78e-4c9c-9b7a-c1346141cd09', '39c0432c-7d06-489a-9ada-4da651c9634f', 'GP', 3916, 9),
    ('6d4923d1-cf2b-48c9-9025-819297271f35', '213bda33-fe68-44c2-9790-a906854afdcd', 'GP', 5513, 20),
    ('6f1bfae2-ddbc-4cc5-b28a-f2ff0ebccbd8', 'abd21f9e-a58f-4609-accc-5d2e48977603', 'GP', 4020, 12),
    ('88673aa8-5fca-492c-ad83-cbe1445a547f', '4bc3e972-abad-4999-a4d3-db33fa1a8171', 'GP', 4381, 14),
    ('d056c984-cfa2-492a-a113-429623260b9d', '2b34b5e8-e286-40e1-9abb-369345ed84a4', 'GP', 4909, 19),
    ('182bb459-6d55-4301-bba6-ae2ae81c2c38', 'e7ac94f0-35d3-4b4c-bb0b-a775c14dacdf', 'GP', 3925, 14),
    ('a64345a3-4553-44b4-b34c-2c75d2044baa', '827da87b-562f-4614-8fb7-604d02e7af48', 'GP', 4529, 16),
    ('8397fc09-f704-48f4-b6f6-8ced5e5b7639', '52936a02-f343-4a58-a6a0-1731274fa0a5', 'GP', 3602, 11),
    ('8013ff11-565f-4595-9072-35cef7f58cd9', 'f46ab825-7d39-40db-9d51-590073ce8a17', 'GP', 4226, 16),
    ('6dcae99e-0666-47c5-8284-1624ccbfe598', '2cfa64f0-153a-49e9-a1fb-7889f2127abf', 'GP', 5793, 11),
    ('b87b1f9f-99ff-4a27-9c37-78e52656f874', '28b0bc43-a811-44e5-8071-0987632bec78', 'GP', 6213, 20),
    ('88be4b88-c4a5-456b-a436-39ffe449b256', '93fe64d3-4dc7-40c7-b4eb-3bd75e018f28', 'GP', 5148, 15),
    ('487bf8da-0a51-4e74-a879-648c7ca5dd03', '93fe64d3-4dc7-40c7-b4eb-3bd75e018f28', '24H', 25378, 170),
    ('4a1c09c9-7b80-41b9-b0ed-0d8b2b3d55df', 'cd378207-864e-49dd-bb96-9b461679faef', 'GP', 4307, 17),
    ('e766b514-87cb-492b-b090-bd3b15f46847', '05d645d0-53e6-462d-ab26-aee0eb28a81b', 'GP', 5839, 15),
    ('22d96e28-7498-4ec9-96ef-e217d55ee0f3', '05d645d0-53e6-462d-ab26-aee0eb28a81b', 'Without Mistral', 5791, 13),
    ('040ba5b2-3715-4378-ba78-e1515e2d0ce7', '4b36c99b-cd92-46aa-b01f-19bfcd5df0cf', 'GP', 4318, 10),
    ('a3ca4ea3-6ce9-4bfb-9e10-4e47c5cbebe0', '5dce909e-99bf-405a-b94e-3c4586be5842', 'GP', 5891, 18),
    ('512af5ba-29e7-4a44-b765-b3b0b20ed10b', '8136cf89-f0e9-496b-b605-f71d7a849027', '300', 4779, 12),
    ('9f60d2da-229b-439d-b533-b98918ce9c52', '24d0ad84-c1b5-4bc9-915c-356e5be1b257', 'GP', 7004, 21),
    ('f0a98fe5-2c4a-40ec-81c9-5f37c4cc4801', '79949ba8-bc44-4cb4-9036-dd85435e438a', 'GP', 5807, 18),
    ('4e28f2fb-6c25-4832-99cb-b46b60d7d420', '24b64cd4-88cc-46f7-906e-de80456b32b6', 'GP', 4005, 14),
    ('c8dfcbd1-9b54-4b10-9764-8f9fb4c9dbb2', '5ba94cde-1373-409d-b8b1-2ba6ebb7377a', 'GP', 5552, 11),
    ('2140a30f-de1f-41a6-a584-b91b72f9a573', '56d08b7a-566c-4b36-9ac0-e3e03259d361', 'GP', 4259, 14),
    ('e7a371b6-32b1-469c-af9a-e709743b2e2f', 'adb56fe2-1d31-4b8d-8641-2d58bd3cb994', 'GP', 4010, 10);

INSERT INTO cars (id, name, class)
VALUES
    ('ktm_xbow', 'KTM Xbow', 'GT2'),
    ('maserati_gt2', 'Maserati GT2', 'GT2'),
    ('audi_r8_lms_gt2', 'Audi R8 LMS GT2', 'GT2'),
    ('mercedes_amg_gt2', 'Mercedes AMG GT2', 'GT2'),
    ('porsche_911_gt2_rs_evo', 'Porsche 911 GT2 RS Evo', 'GT2'),
    ('porsche_935', 'Porsche 935', 'GT2'),
    ('amr_v12_vantage_gt3', 'AMR V12 Vantage GT3', 'GT3'),
    ('audi_r8_lms', 'Audi R8 LMS', 'GT3'),
    ('bentley_continental_gt3_2016', 'Bentley Continental GT3 2016', 'GT3'),
    ('bentley_continental_gt3_2018', 'Bentley Continental GT3 2018', 'GT3'),
    ('bmw_m6_gt3', 'BMW M6 GT3', 'GT3'),
    ('jaguar_g3', 'Jaguar G3', 'GT3'),
    ('ferrari_488_gt3', 'Ferrari 488 GT3', 'GT3'),
    ('honda_nsx_gt3', 'Honda NSX GT3', 'GT3'),
    ('lamborghini_gallardo_rex', 'Lamborghini Gallardo Rex', 'GT3'),
    ('lamborghini_huracan_gt3', 'Lamborghini Huracan GT3', 'GT3'),
    ('lamborghini_huracan_st', 'Lamborghini Huracan ST', 'GT3'),
    ('lexus_rc_f_gt3', 'Lexus RC F GT3', 'GT3'),
    ('mclaren_650s_gt3', 'McLaren 650S GT3', 'GT3'),
    ('mercedes_amg_gt3', 'Mercedes AMG GT3', 'GT3'),
    ('nissan_gt_r_gt3_2017', 'Nissan GTR R GT3 2017', 'GT3'),
    ('nissan_gt_r_gt3_2018', 'Nissan GTR R GT3 2018', 'GT3'),
    ('porsche_991_gt3_r', 'Porsche 991 GT3 R', 'GT3'),
    ('porsche_991ii_gt3_cup', 'Porsche 991II GT3 Cup', 'GT3'),
    ('amr_v8_vantage_gt3', 'AMR V8 Vantage GT3', 'GT3'),
    ('audi_r8_lms_evo', 'Audi R8 LMS Evo', 'GT3'),
    ('honda_nsx_gt3_evo', 'Honda NSX GT3 Evo', 'GT3'),
    ('lamborghini_huracan_gt3_evo', 'Lamborghini Huracan GT3 Evo', 'GT3'),
    ('mclaren_720s_gt3', 'McLaren 720S GT3', 'GT3'),
    ('porsche_991ii_gt3_r', 'Porsche 911II GT3 R', 'GT3'),
    ('ferrari_488_gt3_evo', 'Ferrari 488 GT3 Evo', 'GT3'),
    ('mercedes_amg_gt3_evo', 'Mercedes AMG GT3 Evo', 'GT3'),
    ('bmw_m4_gt3', 'BMW M4 GT3', 'GT3'),
    ('audi_r8_lms_evo_ii', 'Audi R8 LMS Evo II', 'GT3'),
    ('bmw_m2_cs_racing', 'BMW M2 CS Racing', 'GT3'),
    ('ferrari_488_challenge_evo', 'Ferrari 488 Challenge Evo', 'GT3'),
    ('lamborghini_huracan_st_evo2', 'Lamborghini Huracan ST Evo2', 'GT3'),
    ('porsche_992_gt3_cup', 'Porsche 992 GT3 Cup', 'GT3'),
    ('ferrari_296_gt3', 'Ferrari 296 GT3', 'GT3'),
    ('lamborghini_huracan_gt3_evo2', 'Lamborghini Huracan GT3 Evo2', 'GT3'),
    ('porsche_911_gt3_r', 'Porsche 911 GT3 R', 'GT3'),
    ('alpine_a110_gt4', 'Alpine A110 GT4', 'GT4'),
    ('amr_v8_vantage_gt4', 'AMR V8 Vantage GT4', 'GT4'),
    ('audi_r8_gt4', 'Audi R8 GT4', 'GT4'),
    ('bmw_m4_gt4', 'BMW M4 GT4', 'GT4'),
    ('chevrolet_camaro_gt4r', 'Chevrolet Camaro GT4R', 'GT4'),
    ('ginetta_g55_gt4', 'Ginetta G55 GT4', 'GT4'),
    ('ktm_xbow_gt4', 'KTM Xbow GT4', 'GT4'),
    ('maserati_mc_gt4', 'Maserati MC GT4', 'GT4'),
    ('mclaren_570s_gt4', 'McLaren 570S GT4', 'GT4'),
    ('mercedes_amg_gt4', 'Mercedes AMG GT4', 'GT4'),
    ('porsche_718_cayman_gt4_mr', 'Porsche 718 Cayman GT4 MR', 'GT4');
