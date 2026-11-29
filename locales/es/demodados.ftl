# Textos del historial de la bóveda de demostración (núcleo, demo/mod.rs).

demodados-proposito = Demostración: datos ficticios creados por el asistente
demodados-proposito-perfil = Demostración ({ $perfil }): datos ficticios creados por el asistente
demodados-perfil-confortavel = clase media holgada
demodados-perfil-baixa-renda = bajos ingresos
demodados-perfil-dificuldade = familia con dificultades
demodados-perfil-sozinho = persona joven que vive sola
demodados-perfil-aposentado = jubilación

## Cuentas

demodados-conta = Cuenta { $banco }
demodados-cartao = Tarjeta { $banco }
demodados-reserva = Ahorros { $banco }
demodados-corretora = Corredora de bolsa
demodados-corretora-instituicao = Corredora de bolsa
demodados-previdencia = Plan de pensiones { $banco }
demodados-cripto-corretora = Exchange de cripto
demodados-cripto-corretora-instituicao = Exchange de cripto (ejemplo)
demodados-cripto-carteira = Billetera propia de cripto
demodados-fundo-aposentadoria = Fondo de jubilación { $banco }
demodados-ativo-nota = Activo de la bóveda de demostración: cotizaciones ficticias.
demodados-meta-reserva = Fondo de emergencia

## Ingresos

demodados-empresas = Acme Tecnología, Grupo Horizonte, Hospital Santa Clara, Constructora Alborada, Banco Meridiano, Colegio Nuevo Saber
demodados-salario = Sueldo { $empresa }
demodados-aposentadoria = Jubilación
demodados-13-primeira = Aguinaldo (1.ª cuota)
demodados-13-segunda = Aguinaldo (2.ª cuota)
demodados-subsidio-natal = Paga extra de Navidad
demodados-subsidio-ferias = Paga extra de vacaciones
demodados-clientes = Cliente A, Cliente B, Cliente C, Proyecto
demodados-recebimento = Cobro { $cliente }
demodados-aluguel-recebido = Alquiler cobrado (departamento)
demodados-beneficio = Ayuda del gobierno

## Casa

demodados-aluguel = Alquiler
demodados-condominio = Expensas
demodados-luz = Factura de luz
demodados-agua = Factura de agua
demodados-internet = Internet de fibra
demodados-celular = Plan de celular
demodados-multa-atraso = Recargo e intereses por atraso ({ $conta })

## Día a día

demodados-mercados = Supermercado, Walmart, Carrefour, Mercado del barrio
demodados-padaria = Panadería del barrio
demodados-postos = Shell, YPF, Gasolinera
demodados-estacionamento = Estacionamiento
demodados-ipva = Impuesto y patente del auto
demodados-seguro-carro = Seguro del auto
demodados-revisao = Servicio y cambio de aceite
demodados-apps = Uber, DiDi
demodados-transporte-publico = Recarga de la tarjeta de transporte
demodados-escola = Cuota escolar ({ $nome })
demodados-material = Útiles escolares ({ $nome })
demodados-plano-saude = Seguro médico
demodados-farmacias = Farmacia, Farmacia, Droguería
demodados-restaurantes = Restaurante, Pizzería, Parrilla
demodados-delivery = Rappi, Rappi, PedidosYa
demodados-cinema = Cinépolis, Ticketera, Teatro
demodados-passeios = Parque, Paseo, Museo
demodados-viagem = Viaje de vacaciones
demodados-loja-roupa = Zara
demodados-loja-casa = Tienda de hogar
demodados-loja-eletronicos = Mercado Libre

## Deudas e inversiones

demodados-financiamento-casa = Hipoteca del departamento
demodados-financiamento-carro = Préstamo del auto
demodados-emprestimo-pessoal = Préstamo personal
demodados-parcela = Cuota { $contrato }
demodados-juros-rotativo = Intereses del saldo de la tarjeta
demodados-juros-cheque-especial = Intereses del descubierto
demodados-rendimento-reserva = Rendimiento de los ahorros
demodados-aporte-reserva = Aporte a los ahorros
demodados-aporte-corretora = Aporte a la corredora
demodados-aporte-previdencia = Aporte al plan de pensiones

## Día a día (demo/daily.rs)

demodados-atacarejo = Mayorista (compra del mes)
demodados-mercado-bairro = Verdulería, Carnicería, Feria, Almacén
demodados-lanches = Café, Cafetería, Panadería (desayuno), Almuerzo
demodados-bares = Bar, Cervecería, Taberna
demodados-streaming = Netflix, Spotify, Amazon Prime, Disney+, Max, YouTube Premium, iCloud+
demodados-pessoas = Rosa (limpieza), Marcos, Julia, Tía Lucía
demodados-envio-br = Pix a { $nome }
demodados-envio-pt = MB WAY a { $nome }
demodados-envio-us = Zelle a { $nome }
demodados-envio-outro = Transferencia a { $nome }
demodados-recebido-br = Pix de { $nome }
demodados-recebido-pt = MB WAY de { $nome }
demodados-recebido-us = Zelle de { $nome }
demodados-recebido-outro = Transferencia de { $nome }
demodados-tarifa-pacote = Comisión de mantenimiento de la cuenta
demodados-consulta = Consulta médica
demodados-doacao = Donación mensual (hogar de ancianos)
demodados-presente-neto = Regalo para los nietos
demodados-academia = Gimnasio
demodados-pet-shop = Tienda de mascotas (alimento)
demodados-veterinario = Veterinario
demodados-salao = Peluquería
demodados-gas = Garrafa de gas
demodados-lojas-presente = Zara, Librería, Juguetería, Tienda departamental
demodados-compra-parcelada = Smart TV 55", Celular nuevo, Notebook, Heladera
demodados-fgts = FGTS { $empresa }
demodados-fgts-deposito = Depósito FGTS (período { $mes })
demodados-fgts-jam = Crédito de JAM { $coef }
demodados-fgts-distribuicao = Distribución de resultados { $ano }
demodados-bem-imovel = Departamento
demodados-bem-carro = Auto familiar

## Espanha: lojas, corretoras e apps do país (iguais em todos os idiomas; demo/texts.rs)

demodados-corretora--es = Corredora MyInvestor
demodados-corretora-instituicao--es = MyInvestor
demodados-mercados--es = Mercadona, Carrefour, Lidl, Dia
demodados-postos--es = Repsol, Cepsa, BP
demodados-apps--es = Uber, Cabify
demodados-farmacias--es = Farmacia, Farmacia, Parafarmacia
demodados-delivery--es = Glovo, Just Eat, Uber Eats
demodados-cinema--es = Cines Yelmo, Entradas.com, Teatro
demodados-loja-roupa--es = Zara
demodados-loja-casa--es = IKEA
demodados-loja-eletronicos--es = MediaMarkt
demodados-atacarejo--es = Makro (compra del mes)
demodados-lojas-presente--es = El Corte Inglés, Fnac, Casa del Libro, Juguettos
