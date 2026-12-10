using System.IO;
using System.Text;

namespace eLePhant.eDonkey;

internal struct ParameterWriter
{
	private const short typeParameter = 1;

	private byte m_type;

	private object m_id;

	private object m_value;

	public ParameterWriter(byte id, uint value, BinaryWriter writer)
	{
		m_type = 3;
		m_id = id;
		m_value = value;
		Serialize(writer);
	}

	public ParameterWriter(byte id, uint value)
	{
		m_type = 3;
		m_id = id;
		m_value = value;
	}

	public ParameterWriter(byte id, string value, BinaryWriter writer)
	{
		m_type = 2;
		m_id = id;
		m_value = value;
		Serialize(writer);
	}

	public ParameterWriter(byte id, string value)
	{
		m_type = 2;
		m_id = id;
		m_value = value;
	}

	public ParameterWriter(string id, uint value, BinaryWriter writer)
	{
		m_type = 3;
		m_id = id;
		m_value = value;
		Serialize(writer);
	}

	public ParameterWriter(string id, uint value)
	{
		m_type = 3;
		m_id = id;
		m_value = value;
	}

	public ParameterWriter(string id, string value, BinaryWriter writer)
	{
		m_type = 2;
		m_id = id;
		m_value = value;
		Serialize(writer);
	}

	public ParameterWriter(string id, string value)
	{
		m_type = 2;
		m_id = id;
		m_value = value;
	}

	public void Serialize(BinaryWriter writer)
	{
		if (m_id is string)
		{
			SerializeString(writer);
		}
		else
		{
			SerializeNumeric(writer);
		}
	}

	internal void SerializeNumeric(BinaryWriter writer)
	{
		byte value = (byte)m_id;
		writer.Write(m_type);
		writer.Write((short)1);
		writer.Write(value);
		if (m_value is string)
		{
			string s = (string)m_value;
			byte[] bytes = Encoding.UTF8.GetBytes(s);
			writer.Write((ushort)bytes.Length);
			writer.Write(bytes);
		}
		else
		{
			uint value2 = (uint)m_value;
			writer.Write(value2);
		}
	}

	internal void SerializeString(BinaryWriter writer)
	{
		string text = (string)m_id;
		writer.Write(m_type);
		writer.Write((ushort)text.ToCharArray().Length);
		writer.Write(text.ToCharArray());
		if (m_value is string)
		{
			string s = (string)m_value;
			byte[] bytes = Encoding.UTF8.GetBytes(s);
			writer.Write((ushort)bytes.Length);
			writer.Write(bytes);
		}
		else
		{
			uint value = (uint)m_value;
			writer.Write(value);
		}
	}
}
